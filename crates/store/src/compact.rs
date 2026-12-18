//! Reclaim unused pages without replacing a live database or rebuilding it on every open.

use std::path::Path;

use rusqlite::Connection;

use crate::{Result, Store};

const INCREMENTAL: u32 = 2;
const BATCH: u32 = 256;

/// WAL creates the first page, after which enabling pointer maps requires a full rebuild.
pub(crate) fn initialize(conn: &Connection) -> Result<()> {
    if conn.pragma_query_one::<u64>(None, "page_count")? == 0 {
        conn.pragma_update(None, "auto_vacuum", INCREMENTAL)?;
    }
    Ok(())
}

/// A successful rebuild persists the mode, including across a crash before the next start.
pub(crate) fn upgrade(conn: &Connection, path: &Path) -> Result<()> {
    if conn.pragma_query_one::<u32>(None, "auto_vacuum")? != 0 {
        return Ok(());
    }
    if !checkpoint(conn)? {
        tracing::warn!("database in use, deferring compaction until next startup");
        return Ok(());
    }
    let bytes = used_bytes(conn)?;
    if !has_room(path, bytes) {
        return Ok(());
    }
    tracing::info!(
        bytes,
        "compacting database before startup, this can take minutes"
    );
    // VACUUM builds a temporary copy. Avoid holding the entire history in RAM.
    conn.pragma_update(None, "temp_store", "FILE")?;
    let result = conn.execute_batch("PRAGMA auto_vacuum=INCREMENTAL; VACUUM");
    // A failed rebuild can also leave a large WAL behind.
    let truncated = checkpoint(conn);
    conn.pragma_update(None, "temp_store", "MEMORY")?;
    result?;
    if truncated? {
        tracing::info!("compacted database");
    } else {
        tracing::info!("compacted database, waiting for readers before shrinking the file");
    }
    Ok(())
}

fn checkpoint(conn: &Connection) -> Result<bool> {
    let busy: bool = conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0))?;
    Ok(!busy)
}

pub(crate) fn used_bytes(conn: &Connection) -> Result<u64> {
    let pages: u64 = conn.pragma_query_one(None, "page_count")?;
    let free: u64 = conn.pragma_query_one(None, "freelist_count")?;
    let size: u64 = conn.pragma_query_one(None, "page_size")?;
    Ok((pages - free) * size)
}

#[cfg(unix)]
fn has_room(path: &Path, bytes: u64) -> bool {
    match check_space(path, bytes) {
        Ok(true) => true,
        Ok(false) => {
            tracing::warn!(
                bytes,
                "insufficient space for database and temporary copy, deferring compaction"
            );
            false
        }
        Err(error) => {
            tracing::warn!(%error, "cannot check disk space, deferring compaction");
            false
        }
    }
}

impl Store {
    /// Free space available to the server on the main database volume, when measurable.
    pub async fn database_free_bytes(&self) -> Result<Option<u64>> {
        #[cfg(unix)]
        {
            self.read(|conn| {
                let Some(path) = conn.path().filter(|path| !path.is_empty()) else {
                    return Ok(None);
                };
                match available(Path::new(path)) {
                    Ok(bytes) => Ok(Some(bytes)),
                    Err(error) => {
                        tracing::debug!(%error, "cannot measure free space on database volume");
                        Ok(None)
                    }
                }
            })
            .await
        }
        #[cfg(not(unix))]
        {
            Ok(None)
        }
    }
}

/// Bytes on the file's volume available to the server user.
#[cfg(unix)]
pub(crate) fn available(path: &Path) -> std::io::Result<u64> {
    let space = rustix::fs::statvfs(path)?;
    Ok(space.f_bavail.saturating_mul(space.f_frsize))
}

#[cfg(unix)]
fn check_space(path: &Path, bytes: u64) -> std::io::Result<bool> {
    use rustix::fs::{Access, access};
    use std::os::unix::fs::MetadataExt;

    // Follow the bundled SQLite Unix VFS search order.
    let temp = [
        std::env::var_os("SQLITE_TMPDIR"),
        std::env::var_os("TMPDIR"),
    ]
    .into_iter()
    .flatten()
    .chain(["/var/tmp", "/usr/tmp", "/tmp", "."].map(Into::into))
    .map(std::path::PathBuf::from)
    .find(|dir| dir.is_dir() && access(dir, Access::WRITE_OK | Access::EXEC_OK).is_ok())
    .ok_or(std::io::ErrorKind::NotFound)?;
    let same_disk = temp.metadata()?.dev() == path.metadata()?.dev();
    Ok(if same_disk {
        available(path)? >= bytes.saturating_mul(2)
    } else {
        available(path)? >= bytes && available(&temp)? >= bytes
    })
}

#[cfg(not(unix))]
fn has_room(_: &Path, _: u64) -> bool {
    true
}

/// One maintenance tick frees at most 1 MiB with the default page size.
pub(crate) fn reclaim(conn: &Connection) -> Result<()> {
    // Let small deletes feed subsequent inserts without shrinking and regrowing the file.
    if conn.pragma_query_one::<u32>(None, "freelist_count")? < BATCH
        || conn.pragma_query_one::<u32>(None, "auto_vacuum")? != INCREMENTAL
    {
        return Ok(());
    }
    // SQLite returns one row per reclaimed page. Stopping after the first frees only one.
    let mut vacuum = conn.prepare_cached(&format!("PRAGMA incremental_vacuum({BATCH})"))?;
    let mut rows = vacuum.query([])?;
    while rows.next()?.is_some() {}
    conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE)")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn memory_store_has_no_disk_budget() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.database_free_bytes().await.unwrap(), None);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn file_store_reports_its_volume() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open_with_readers(&dir.path().join("test.db"), 1).unwrap();
        assert!(store.database_free_bytes().await.unwrap().is_some());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_rebuild_larger_than_available_disk() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!check_space(dir.path(), u64::MAX).unwrap());
    }

    #[test]
    fn interrupted_rebuild_keeps_the_old_mode_and_can_retry() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("db");
        let db = Connection::open(&path).unwrap();
        db.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA temp_store=MEMORY;
             CREATE TABLE plays(id INTEGER PRIMARY KEY);
             INSERT INTO plays VALUES(42);
             PRAGMA wal_checkpoint(TRUNCATE);
             PRAGMA query_only=ON;",
        )
        .unwrap();
        assert!(upgrade(&db, &path).is_err());
        let pragma = |name| db.pragma_query_one::<u32>(None, name).unwrap();
        assert_eq!(pragma("temp_store"), 2);
        assert_eq!(pragma("auto_vacuum"), 0);
        db.pragma_update(None, "query_only", false).unwrap();
        upgrade(&db, &path).unwrap();
        assert_eq!(pragma("auto_vacuum"), INCREMENTAL);
        assert_eq!(
            db.query_row("SELECT id FROM plays", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            42
        );
    }
}
