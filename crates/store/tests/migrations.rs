//! Migrations over a database that already holds data.

use lfm_store::{Kind, Page, Period, Store, TopQuery};
use rusqlite::Connection;

const BEFORE_SPELLINGS: [&str; 7] = [
    include_str!("../../../migrations/0001_init.sql"),
    include_str!("../../../migrations/0002_details.sql"),
    include_str!("../../../migrations/0003_track_artist_mbid.sql"),
    include_str!("../../../migrations/0004_upstream_cache_headers.sql"),
    include_str!("../../../migrations/0005_write_through.sql"),
    include_str!("../../../migrations/0006_library.sql"),
    include_str!("../../../migrations/0007_unique_lastfm_link.sql"),
];

/// Rebuilding `tracks` keeps loved tracks, which reference it, and every track's spelling.
#[tokio::test]
async fn tracks_are_rebuilt_with_loved_tracks_pointing_at_them() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old.db");
    let conn = old_database(&path).unwrap();
    conn.execute_batch(
        "INSERT INTO artists (id, name, name_fold) VALUES (1, 'twenty one pilots', 'twenty one pilots');
         INSERT INTO tracks (id, artist_id, name, name_fold, artist_name)
             VALUES (5, 1, 'Heathens', 'heathens', 'Twenty One Pilots'),
                    (6, 1, 'Ride', 'ride', NULL);
         INSERT INTO users (id, name, name_fold) VALUES (1, 'alice', 'alice');
         INSERT INTO loved (user_id, track_id, uts) VALUES (1, 5, 100);
         INSERT INTO scrobbles (user_id, uts, seq, track_id, artist_id) VALUES (1, 100, 0, 5, 1);
         INSERT INTO user_track_total (user_id, period, track_id, plays) VALUES (1, 0, 5, 1);
         INSERT INTO user_track_hist (user_id, period, plays, n) VALUES (1, 0, 1, 1);",
    )
    .unwrap();
    drop(conn);

    let store = Store::open(&path).unwrap();
    let query = TopQuery {
        kind: Kind::Track,
        period: Period::Overall,
        now: 200,
    };
    let top = store
        .top(lfm_store::UserId(1), query, Page::new(1, 10))
        .await
        .unwrap();
    let track = &top.items[0].entity;
    assert_eq!(track.name, "Heathens");
    assert_eq!(track.artist.as_ref().unwrap().name, "Twenty One Pilots");
    drop(store);
    let conn = Connection::open(&path).unwrap();
    let spellings: Vec<(i64, String)> = conn
        .prepare("SELECT id, artist_spelling FROM tracks ORDER BY id")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    let want = [(5, "Twenty One Pilots"), (6, "twenty one pilots")];
    assert_eq!(spellings, want.map(|(id, s)| (id, s.to_owned())));
    let loved: i64 = conn
        .query_row("SELECT track_id FROM loved", [], |row| row.get(0))
        .unwrap();
    assert_eq!(loved, 5);
}

#[test]
fn first_open_reclaims_space_and_preserves_same_second_plays() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("upgrade.db");
    let conn = old_database(&path).unwrap();
    conn.execute_batch(
        "INSERT INTO artists (id, name, name_fold) VALUES (1, 'Artist', 'artist');
         INSERT INTO tracks (id, artist_id, name, name_fold) VALUES (1, 1, 'Song', 'song');
         INSERT INTO users (id, name, name_fold) VALUES (1, 'alice', 'alice');
         INSERT INTO scrobbles VALUES (1, 42, 0, 1, NULL, 1), (1, 42, 1, 1, NULL, 1);
         INSERT INTO user_track_rollup VALUES (1, 0, 0, 1, 2);
         CREATE TABLE scratch AS SELECT zeroblob(2000000);
         DROP TABLE scratch;",
    )
    .unwrap();
    drop(conn);
    let before = path.metadata().unwrap().len();
    let _store = Store::open_with_readers(&path, 1).unwrap();
    let db = Connection::open(&path).unwrap();
    assert!(path.metadata().unwrap().len() < before / 2);
    assert_eq!(db.pragma_query_one::<u32>(None, "auto_vacuum").unwrap(), 2);
    let count: i64 = db
        .query_row("SELECT count(*) FROM scrobbles", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 2);
    assert_eq!(
        db.pragma_query_one::<String>(None, "integrity_check")
            .unwrap(),
        "ok"
    );
}

#[tokio::test]
async fn maintenance_reclaims_bounded_batches_without_rebuilding_on_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("incremental.db");
    let store = Store::open_with_readers(&path, 1).unwrap();
    let db = Connection::open(&path).unwrap();
    let pragma = |name| db.pragma_query_one::<u64>(None, name).unwrap();
    assert_eq!(pragma("auto_vacuum"), 2);
    db.execute_batch(
        "CREATE TABLE scratch AS SELECT zeroblob(3000000);
         DROP TABLE scratch;
         PRAGMA wal_checkpoint(TRUNCATE);",
    )
    .unwrap();
    let free = pragma("freelist_count");
    assert!(free > 256);
    let size = path.metadata().unwrap().len();
    drop(store);
    let reopened = Store::open_with_readers(&path, 1).unwrap();
    assert!(!dir.path().join("incremental.db.pre-upgrade").exists());
    assert_eq!(pragma("freelist_count"), free);
    reopened.reclaim_pages().await.unwrap();
    assert_eq!(pragma("freelist_count"), free - 256);
    assert!(path.metadata().unwrap().len() < size);
    for _ in 0..free.div_ceil(256) {
        reopened.reclaim_pages().await.unwrap();
    }
    assert_eq!(pragma("freelist_count"), free % 256);
    assert_eq!(
        db.pragma_query_one::<String>(None, "integrity_check")
            .unwrap(),
        "ok"
    );
}

fn old_database(path: &std::path::Path) -> rusqlite::Result<Connection> {
    let db = Connection::open(path)?;
    db.execute_batch(
        "PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;",
    )?;
    for sql in BEFORE_SPELLINGS {
        db.execute_batch(sql)?;
    }
    db.pragma_update(None, "user_version", BEFORE_SPELLINGS.len())?;
    Ok(db)
}

#[test]
fn backup_includes_uncheckpointed_writes_and_survives_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.db");
    let backup = dir.path().join("test.db.pre-upgrade");
    let db = old_database(&path).unwrap();
    db.execute_batch("INSERT INTO users(id,name,name_fold) VALUES (7,'Alice','alice')")
        .unwrap();
    drop(Store::open_with_readers(&path, 1).unwrap());
    drop(db);
    let snapshot = Connection::open(&backup).unwrap();
    assert_eq!(
        snapshot
            .pragma_query_one::<usize>(None, "user_version")
            .unwrap(),
        7
    );
    let name: String = snapshot
        .query_row("SELECT name FROM users WHERE id=7", [], |r| r.get(0))
        .unwrap();
    assert_eq!(name, "Alice");
    drop(snapshot);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(backup.metadata().unwrap().permissions().mode() & 0o077, 0);
    }
    let original = std::fs::read(&backup).unwrap();
    drop(Store::open_with_readers(&path, 1).unwrap());
    assert_eq!(std::fs::read(&backup).unwrap(), original);
}

#[test]
fn failed_backup_preserves_previous_copy_and_blocks_migration() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.db");
    let backup = dir.path().join("test.db.pre-upgrade");
    let db = old_database(&path).unwrap();
    std::fs::write(&backup, b"previous copy").unwrap();
    std::fs::write(dir.path().join("test.db.pre-upgrade-wal"), b"busy").unwrap();
    assert!(matches!(
        Store::open_with_readers(&path, 1),
        Err(lfm_store::StoreError::Backup(_))
    ));
    assert_eq!(
        db.pragma_query_one::<usize>(None, "user_version").unwrap(),
        7
    );
    assert_eq!(std::fs::read(&backup).unwrap(), b"previous copy");
}

#[test]
fn later_migration_failure_rolls_back_the_whole_upgrade() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.db");
    let db = old_database(&path).unwrap();
    db.execute_batch("CREATE TABLE track_blocks(dummy)")
        .unwrap();
    assert!(matches!(
        Store::open_with_readers(&path, 1),
        Err(lfm_store::StoreError::Sqlite(_))
    ));
    assert_eq!(
        db.pragma_query_one::<usize>(None, "user_version").unwrap(),
        7
    );
    db.execute_batch("DROP TABLE track_blocks").unwrap();
    drop(Store::open_with_readers(&path, 1).unwrap());
    let backup = Connection::open(dir.path().join("test.db.pre-upgrade")).unwrap();
    assert_eq!(
        backup
            .pragma_query_one::<usize>(None, "user_version")
            .unwrap(),
        7
    );
    assert!(backup.prepare("SELECT * FROM track_blocks").is_err());
}

#[test]
fn retry_cleans_only_known_staging_files() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.db");
    drop(old_database(&path).unwrap());
    let staging = dir.path().join("test.db.pre-upgrade.tmp");
    std::fs::create_dir(&staging).unwrap();
    std::fs::write(staging.join("snapshot"), b"partial").unwrap();
    std::fs::write(staging.join("snapshot-wal"), b"partial").unwrap();
    drop(Store::open_with_readers(&path, 1).unwrap());
    assert!(!staging.exists());
}

#[cfg(unix)]
#[test]
fn refuses_a_symlink_in_place_of_the_staging_directory() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.db");
    drop(old_database(&path).unwrap());
    let file = dir.path().join("snapshot");
    std::fs::write(&file, b"unrelated").unwrap();
    std::os::unix::fs::symlink(dir.path(), dir.path().join("test.db.pre-upgrade.tmp")).unwrap();
    assert!(Store::open_with_readers(&path, 1).is_err());
    assert!(file.exists());
}

#[tokio::test]
async fn upgrade_discards_regenerable_data_and_keeps_the_original_backup() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.db");
    let old = old_database(&path).unwrap();
    old.execute_batch(
        "INSERT INTO upstream_cache(key,format,body,status,fetched_at,expires_at)
         VALUES('key','xml',X'01',200,10,20);",
    )
    .unwrap();
    drop(old);
    let store = Store::open_with_readers(&path, 1).unwrap();
    let db = Connection::open(&path).unwrap();
    let old_objects = "SELECT name FROM sqlite_schema WHERE name IN
        ('scrobbles_artist','user_artist_tie','user_album_tie','user_track_tie','upstream_cache')";
    assert!(!db.prepare(old_objects).unwrap().exists([]).unwrap());
    let backup = Connection::open(dir.path().join("test.db.pre-upgrade")).unwrap();
    assert!(
        backup
            .prepare("SELECT 1 FROM upstream_cache")
            .unwrap()
            .exists([])
            .unwrap()
    );
    assert!(store.cache_get("key", "xml").await.unwrap().is_none());
}

#[test]
fn future_schema_is_rejected_before_wal_backup_or_restore() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("future.db");
    let db = old_database(&path).unwrap();
    db.execute_batch("PRAGMA journal_mode=DELETE; PRAGMA user_version=100000")
        .unwrap();
    drop(db);
    let original = std::fs::read(&path).unwrap();
    assert!(matches!(
        Store::open_with_readers(&path, 1),
        Err(lfm_store::StoreError::NewerSchema {
            applied: 100_000,
            ..
        })
    ));
    assert_eq!(original, std::fs::read(&path).unwrap());
    assert!(!dir.path().join("future.db.pre-upgrade").exists());
    let target = dir.path().join("restore.db");
    assert!(lfm_store::restore_backup(&path, &target).is_err());
    assert!(!target.exists());
}

#[test]
fn recovery_preserves_version_and_refuses_existing_files_and_logs() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("old.db");
    let target = dir.path().join("restored.db");
    let db = old_database(&source).unwrap();
    db.execute_batch("INSERT INTO users(id, name, name_fold) VALUES(1, 'Alice', 'alice')")
        .unwrap();
    drop(db);
    drop(Store::open_with_readers(&source, 1).unwrap());
    let backup = dir.path().join("old.db.pre-upgrade");
    let log = dir.path().join("restored.db-wal");
    std::fs::write(&log, b"existing log").unwrap();
    assert!(lfm_store::restore_backup(&backup, &target).is_err());
    assert!(!target.exists());
    std::fs::remove_file(log).unwrap();
    lfm_store::restore_backup(&backup, &target).unwrap();
    assert!(lfm_store::restore_backup(&backup, &target).is_err());
    let restored = Connection::open(target).unwrap();
    assert_eq!(
        restored
            .pragma_query_one::<usize>(None, "user_version")
            .unwrap(),
        7
    );
    let name: String = restored
        .query_row("SELECT name FROM users", [], |r| r.get(0))
        .unwrap();
    assert_eq!(name, "Alice");
}
