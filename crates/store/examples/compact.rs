//! Makes a compact, checked copy of an existing `FastFM` database without replacing the source.

use std::error::Error;
use std::path::Path;

use lfm_store::compact_copy as compact;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let (Some(source), Some(destination), None) = (args.next(), args.next(), args.next()) else {
        return Err("usage: compact SOURCE.db DESTINATION.db".into());
    };
    compact(Path::new(&source), Path::new(&destination))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    #[cfg(unix)]
    #[test]
    fn refuses_dangling_sidecar_links() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("source.db");
        let db = Connection::open(&source)?;
        db.execute_batch("CREATE TABLE scrobbles(user_id, uts, seq)")?;
        std::os::unix::fs::symlink("missing", dir.path().join("copy.db-wal"))?;
        let target = dir.path().join("copy.db");
        assert!(compact(&source, &target).is_err());
        assert!(!target.exists());
        Ok(())
    }

    #[test]
    fn preserves_duplicates_and_refuses_to_overwrite() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("source.db");
        let target = dir.path().join("copy.db");
        let db = Connection::open(&source)?;
        db.execute_batch(
            "PRAGMA journal_mode=WAL;
             CREATE TABLE scrobbles(user_id INTEGER, uts INTEGER, seq INTEGER);
             INSERT INTO scrobbles VALUES (1, 100, 0), (1, 100, 1);
             CREATE TABLE scratch AS SELECT zeroblob(100000);
             DROP TABLE scratch;",
        )?;
        compact(&source, &target)?;
        assert!(compact(&source, &target).is_err());
        let copy = Connection::open(&target)?;
        assert_eq!(copy.pragma_query_one::<u32>(None, "auto_vacuum")?, 2);
        let count: u64 = copy.query_row("SELECT count(*) FROM scrobbles", [], |r| r.get(0))?;
        assert_eq!(count, 2);
        let pages =
            |conn: &Connection| conn.pragma_query_value(None, "page_count", |r| r.get::<_, u64>(0));
        assert!(pages(&copy)? < pages(&db)?);
        Ok(())
    }
}
