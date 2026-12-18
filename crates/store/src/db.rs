//! Opening connections, pragmas, and migrations.

use std::path::Path;

use rusqlite::{Connection, OpenFlags, OptionalExtension};

use crate::error::{Result, StoreError};

/// Numbered migrations, applied in order. `PRAGMA user_version` holds how many have run.
const MIGRATIONS: &[&str] = &[
    include_str!("../../../migrations/0001_init.sql"),
    include_str!("../../../migrations/0002_details.sql"),
    include_str!("../../../migrations/0003_track_artist_mbid.sql"),
    include_str!("../../../migrations/0004_upstream_cache_headers.sql"),
    include_str!("../../../migrations/0005_write_through.sql"),
    include_str!("../../../migrations/0006_library.sql"),
    include_str!("../../../migrations/0007_unique_lastfm_link.sql"),
    include_str!("../../../migrations/0008_track_artist_spelling.sql"),
    include_str!("../../../migrations/0009_album_artist_spelling.sql"),
    include_str!("../../../migrations/0010_reconcile_state.sql"),
    include_str!("../../../migrations/0011_profile_requests.sql"),
    include_str!("../../../migrations/0012_compressed_cache.sql"),
    include_str!("../../../migrations/0013_api_traffic.sql"),
    include_str!("../../../migrations/0014_track_blocks.sql"),
    include_str!("../../../migrations/0015_upstream_cache.sql"),
    include_str!("../../../migrations/0016_unused_counts.sql"),
    include_str!("../../../migrations/0017_profile_follows.sql"),
];

/// Prepared statements kept per connection. The store uses fewer than this.
const STATEMENT_CACHE: usize = 256;

/// Memory settings of every connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tuning {
    /// SQLite's own page cache per connection, in MiB.
    pub cache_mib: u32,
    /// How much of the file each connection maps, in MiB. Mapped pages are the OS page cache,
    /// shared by all connections, but each connection's mapping counts towards the process's
    /// resident size again.
    pub mmap_mib: u32,
}

impl Default for Tuning {
    /// 8 MiB of cache and no mapping. Measured with 15 users (1.78M scrobbles, 320 MB) under
    /// 50 clients paging through history: 210 MB resident against 1.9 GB with a 64 MiB cache
    /// and a 16 GiB mapping per connection, at the same throughput, since the OS page cache
    /// serves the reads either way.
    fn default() -> Self {
        Self {
            cache_mib: 8,
            mmap_mib: 0,
        }
    }
}

/// Opens the writer connection, switches to WAL, and applies pending migrations.
pub(crate) fn open_writer(path: &Path, tuning: Tuning) -> Result<Connection> {
    let mut conn = Connection::open(path)?;
    conn.pragma_update(None, "trusted_schema", false)?;
    schema_version(&conn)?;
    crate::compact::initialize(&conn)?;
    conn.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get::<_, String>(0))?;
    configure(&conn, tuning)?;
    migrate(&mut conn, Some(path))?;
    conn.pragma_update(None, "foreign_keys", true)?;
    if let Err(error) = crate::compact::upgrade(&conn, path) {
        tracing::warn!(%error, "automatic compaction deferred until next startup");
    }
    Ok(conn)
}

/// Opens a read-only connection to a database the writer has already set up.
pub(crate) fn open_reader(path: &Path, tuning: Tuning) -> Result<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(path, flags)?;
    conn.pragma_update(None, "trusted_schema", false)?;
    configure(&conn, tuning)?;
    conn.pragma_update(None, "query_only", true)?;
    Ok(conn)
}

/// Opens a private in-memory database with the full schema.
pub(crate) fn open_memory() -> Result<Connection> {
    let mut conn = Connection::open_in_memory()?;
    configure(&conn, Tuning::default())?;
    migrate(&mut conn, None)?;
    conn.pragma_update(None, "foreign_keys", true)?;
    Ok(conn)
}

fn configure(conn: &Connection, tuning: Tuning) -> Result<()> {
    use rusqlite::functions::FunctionFlags;
    conn.create_scalar_function(
        "lfm_fold",
        1,
        FunctionFlags::SQLITE_UTF8
            | FunctionFlags::SQLITE_DETERMINISTIC
            | FunctionFlags::SQLITE_DIRECTONLY,
        |ctx| Ok(ctx.get::<Option<String>>(0)?.as_deref().map(crate::fold)),
    )?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    conn.set_prepared_statement_cache_capacity(STATEMENT_CACHE);
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "temp_store", "MEMORY")?;
    // A negative cache size is in KiB.
    conn.pragma_update(None, "cache_size", -i64::from(tuning.cache_mib) * 1024)?;
    let mmap = i64::from(tuning.mmap_mib) << 20;
    // In-memory databases answer this pragma with no row.
    conn.pragma_update_and_check(None, "mmap_size", mmap, |row| row.get::<_, i64>(0))
        .optional()?;
    Ok(())
}

pub(crate) fn schema_version(conn: &Connection) -> Result<usize> {
    let applied = conn.pragma_query_one::<usize>(None, "user_version")?;
    let latest = MIGRATIONS.len();
    if applied > latest {
        return Err(StoreError::NewerSchema { applied, latest });
    }
    Ok(applied)
}

/// Runs with foreign keys off, as SQLite's procedure for rebuilding a table requires, and
/// checks them after each step instead. The bundled SQLite turns them on by default.
fn migrate(conn: &mut Connection, path: Option<&Path>) -> Result<()> {
    conn.pragma_update(None, "foreign_keys", false)?;
    // Keep other writers out while the backup connection reads the pre-upgrade state.
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let applied = schema_version(&tx)?;
    if applied == MIGRATIONS.len() {
        return Ok(());
    }
    if let Some(path) = path
        && (applied > 0
            || tx
                .prepare("SELECT 1 FROM sqlite_schema LIMIT 1")?
                .exists([])?)
    {
        crate::backup::before_upgrade(path)?;
    }
    for (index, sql) in MIGRATIONS.iter().enumerate().skip(applied) {
        if index + 1 == 14 {
            let (create, drop_old) = sql
                .split_once("-- pack track counts")
                .ok_or_else(|| StoreError::InvalidValue("missing track conversion step".into()))?;
            tx.execute_batch(create)?;
            crate::track_blocks::migrate(&tx)?;
            tx.execute_batch(drop_old)?;
        } else {
            tx.execute_batch(sql)?;
        }
        let broken: Option<String> = tx
            .query_row("PRAGMA foreign_key_check", [], |row| row.get(0))
            .optional()?;
        if let Some(table) = broken {
            return Err(StoreError::InvalidValue(format!(
                "migration {} broke a foreign key in {table}",
                index + 1
            )));
        }
        tx.pragma_update(None, "user_version", index + 1)?;
    }
    tx.commit()?;
    for index in applied..MIGRATIONS.len() {
        tracing::info!(migration = index + 1, "applied database migration");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::range::PlayMap;
    use crate::{UserId, track_blocks};

    fn before_blocks() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        for sql in MIGRATIONS.iter().take(13) {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 13).unwrap();
        conn
    }

    #[test]
    fn migration_preserves_counts_across_users_buckets_and_block_boundaries() {
        let mut conn = before_blocks();
        conn.execute_batch(
            "WITH RECURSIVE seq(n) AS (VALUES(0) UNION ALL SELECT n+1 FROM seq WHERE n<255)
             INSERT INTO scrobbles SELECT 1, 86400, n, 256, NULL, 1 FROM seq;
             INSERT INTO scrobbles VALUES (1, 86401, 0, 255, NULL, 1), (1, 86402, 0, 511, NULL, 1),
                (2, 86400, 0, 256, NULL, 1), (1, 172800, 0, 256, NULL, 1);
             INSERT INTO user_track_rollup SELECT user_id, 0, uts/86400, track_id, count(*)
             FROM scrobbles GROUP BY user_id, uts/86400, track_id;",
        )
        .unwrap();
        migrate(&mut conn, None).unwrap();
        for (user, day) in [(1, 1), (1, 2), (2, 1)] {
            let mut actual = PlayMap::default();
            track_blocks::sum(&conn, UserId(user), 0, day..day + 1, &mut actual).unwrap();
            let mut stmt = conn
                .prepare(
                    "SELECT track_id, count(*) FROM scrobbles
                 WHERE user_id=?1 AND uts/86400=?2 GROUP BY track_id",
                )
                .unwrap();
            let expected: PlayMap = stmt
                .query_map([user, day], |r| Ok((r.get(0)?, r.get(1)?)))
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap();
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn failed_conversion_keeps_the_original_table_and_schema_version() {
        let mut conn = before_blocks();
        conn.execute_batch("INSERT INTO user_track_rollup VALUES (1, 0, 1, 1, 0)")
            .unwrap();
        assert!(migrate(&mut conn, None).is_err());
        let version: i64 = conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(version, 13);
        assert!(
            conn.prepare("SELECT * FROM user_track_rollup")
                .unwrap()
                .exists([])
                .unwrap()
        );
        assert!(conn.prepare("SELECT * FROM track_blocks").is_err());
    }
}
