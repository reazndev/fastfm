//! Limit live SQLite pages, including indexes, without scanning the response cache.

use rusqlite::Connection;

use crate::{Result, compact};

pub(super) const BUDGET: u64 = 512 << 20;
const BATCH: usize = 64;

pub(super) fn can_write(conn: &Connection, bytes: u64) -> bool {
    if bytes > BUDGET {
        return false;
    }
    #[cfg(unix)]
    if let Some(path) = conn.path().filter(|name| !name.is_empty()) {
        return compact::available(std::path::Path::new(path))
            .is_ok_and(|free| has_space(free, bytes));
    }
    true
}

#[cfg(unix)]
fn has_space(free: u64, bytes: u64) -> bool {
    // Allow for the WAL and the pages it will checkpoint.
    free.saturating_sub(bytes.saturating_mul(2)) >= crate::DISK_RESERVE_BYTES
}

/// If one batch cannot make room, skip this response and let later calls continue eviction.
pub(super) fn make_room(conn: &Connection, target: u64) -> Result<bool> {
    if compact::used_bytes(conn)? <= target {
        return Ok(true);
    }
    let mut oldest = conn.prepare_cached(
        "DELETE FROM upstream_cache WHERE id = (
            SELECT id FROM upstream_cache ORDER BY fetched_at, id LIMIT 1
         )",
    )?;
    for _ in 0..BATCH {
        if oldest.execute([])? == 0 {
            break;
        }
        if compact::used_bytes(conn)? <= target {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn checks_the_reserve_after_accounting_for_wal_growth() {
        let free = crate::DISK_RESERVE_BYTES + 8192;
        assert!(has_space(free, 4096));
        assert!(!has_space(free - 1, 4096));
    }

    #[test]
    fn eviction_is_oldest_first_and_bounded() {
        let db = crate::cache::open(None).unwrap();
        assert!(!db.pragma_query_one::<bool>(None, "trusted_schema").unwrap());
        db.execute_batch(
            "WITH RECURSIVE seq(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM seq WHERE i<100)
             INSERT INTO upstream_cache(key,format,body,status,fetched_at,expires_at,
                                        content_type,headers)
             SELECT i,'xml',zeroblob(8192),200,101-i,200,'text/xml','' FROM seq;",
        )
        .unwrap();
        let target = compact::used_bytes(&db).unwrap() - 4096;
        assert!(make_room(&db, target).unwrap());
        assert!(compact::used_bytes(&db).unwrap() <= target);
        let stats = || {
            db.query_row(
                "SELECT min(fetched_at), count(*) FROM upstream_cache",
                [],
                |row| Ok((row.get::<_, usize>(0)?, row.get::<_, usize>(1)?)),
            )
            .unwrap()
        };
        assert_eq!(stats(), (2, 99));
        assert!(!make_room(&db, 0).unwrap());
        assert_eq!(stats(), (2 + BATCH, 99 - BATCH));
    }
}
