//! Check database copies in a private directory before publishing them.

use std::path::Path;

use rusqlite::{Connection, OpenFlags};

type CopyResult = Result<(), Box<dyn std::error::Error>>;

/// Writes a checked, compact database without overwriting an existing file.
pub fn compact_copy(source: &Path, destination: &Path) -> CopyResult {
    publish(source, destination, CopyKind::Compact)
}

/// Restores a verified snapshot to an unused path without migrating the restored schema.
pub fn restore_backup(source: &Path, destination: &Path) -> crate::Result<()> {
    publish(source, destination, CopyKind::Restore)
        .map_err(|error| crate::StoreError::Backup(format!("{}: {error}", destination.display())))
}

pub(crate) fn before_upgrade(source: &Path) -> crate::Result<()> {
    let mut name = source.as_os_str().to_owned();
    name.push(".pre-upgrade");
    let destination = Path::new(&name);
    tracing::info!(path = %destination.display(), "backing up database before migration");
    publish(source, destination, CopyKind::Upgrade).map_err(|error| {
        crate::StoreError::Backup(format!("{}: {error}", destination.display()))
    })?;
    tracing::info!(path = %destination.display(), "verified database backup");
    Ok(())
}

#[derive(Clone, Copy)]
enum CopyKind {
    Compact,
    Restore,
    Upgrade,
}

fn publish(source: &Path, destination: &Path, kind: CopyKind) -> CopyResult {
    reject_sidecars(destination)?;
    let db = Connection::open_with_flags(source, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.pragma_update(None, "trusted_schema", false)?;
    db.prepare("SELECT user_id, uts, seq FROM scrobbles LIMIT 0")?;
    let directory = destination
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    // Keep SQLite sidecars private until the copy passes both checks.
    let staging = match kind {
        CopyKind::Compact | CopyKind::Restore => private_directory().tempdir_in(directory)?,
        CopyKind::Upgrade => upgrade_staging(directory, destination)?,
    };
    if !matches!(kind, CopyKind::Compact) {
        crate::db::schema_version(&db)?;
        check_room(&db, directory)?;
    }
    let temp = tempfile::Builder::new()
        .prefix("snapshot")
        .rand_bytes(0)
        .tempfile_in(staging.path())?;
    let path = temp.path().to_str().ok_or("output path must be UTF-8")?;
    match kind {
        CopyKind::Compact => {
            db.pragma_update(None, "auto_vacuum", "INCREMENTAL")?;
            db.execute("VACUUM INTO ?1", [path])?;
        }
        CopyKind::Upgrade | CopyKind::Restore => {
            db.backup(rusqlite::MAIN_DB, path, rusqlite::backup::NO_PROGRESS)?;
        }
    }
    verify(&db, path, kind)?;
    temp.as_file().sync_all()?;
    reject_sidecars(destination)?;
    match kind {
        CopyKind::Compact | CopyKind::Restore => temp.persist_noclobber(destination)?,
        CopyKind::Upgrade => temp.persist(destination)?,
    };
    #[cfg(unix)]
    std::fs::File::open(directory)?.sync_all()?;
    Ok(())
}

const SIDECARS: [&str; 3] = ["-wal", "-shm", "-journal"];

// The immediate transaction serializes retries, including cleanup after a hard shutdown.
fn upgrade_staging(directory: &Path, destination: &Path) -> std::io::Result<tempfile::TempDir> {
    use std::io::{Error, ErrorKind};
    let mut name = destination
        .file_name()
        .ok_or_else(|| Error::other("missing backup name"))?
        .to_owned();
    name.push(".tmp");
    let path = directory.join(&name);
    match std::fs::symlink_metadata(&path) {
        Ok(meta) if meta.is_dir() => {
            for suffix in std::iter::once("").chain(SIDECARS) {
                match std::fs::remove_file(path.join(format!("snapshot{suffix}"))) {
                    Err(e) if e.kind() == ErrorKind::NotFound => {}
                    result => result?,
                }
            }
            std::fs::remove_dir(&path)?;
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(e),
        Ok(_) => return Err(Error::other("unexpected backup staging path")),
    }
    private_directory()
        .prefix(&name)
        .rand_bytes(0)
        .tempdir_in(directory)
}

fn private_directory<'a>() -> tempfile::Builder<'a, 'a> {
    let mut builder = tempfile::Builder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(std::fs::Permissions::from_mode(0o700));
    }
    builder
}

fn reject_sidecars(destination: &Path) -> CopyResult {
    for suffix in SIDECARS {
        let mut sidecar = destination.as_os_str().to_owned();
        sidecar.push(suffix);
        match std::fs::symlink_metadata(&sidecar) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
            Ok(_) => return Err("destination still has SQLite sidecar files".into()),
        }
    }
    Ok(())
}

fn check_room(db: &Connection, directory: &Path) -> CopyResult {
    #[cfg(unix)]
    {
        let pages: u64 = db.pragma_query_one(None, "page_count")?;
        let size: u64 = db.pragma_query_one(None, "page_size")?;
        let required = pages.saturating_mul(size);
        if let Ok(free) = crate::compact::available(directory)
            && free < required
        {
            return Err(format!("snapshot needs {required} bytes, only {free} available").into());
        }
    }
    #[cfg(not(unix))]
    let _ = (db, directory);
    Ok(())
}

fn verify(db: &Connection, path: &str, kind: CopyKind) -> CopyResult {
    // Reopen the isolated snapshot as a writable database before publishing it.
    let mut copy = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    copy.pragma_update(None, "trusted_schema", false)?;
    let tx = copy.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let check: String = tx.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    if check != "ok" {
        return Err(check.into());
    }
    if tx.prepare("PRAGMA foreign_key_check")?.exists([])? {
        return Err("foreign key check failed".into());
    }
    // A manual compact copy can have a live source which advances during verification.
    if !matches!(kind, CopyKind::Compact) {
        let count = |conn: &Connection| {
            conn.query_row("SELECT count(*) FROM scrobbles", [], |row| {
                row.get::<_, u64>(0)
            })
        };
        if crate::db::schema_version(db)? != crate::db::schema_version(&tx)?
            || count(db)? != count(&tx)?
        {
            return Err("snapshot differs from source schema or scrobble count".into());
        }
    }
    tx.rollback()?;
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn staging_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = private_directory().tempdir().unwrap();
        assert_eq!(
            dir.path().metadata().unwrap().permissions().mode() & 0o077,
            0
        );
    }
}
