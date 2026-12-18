//! The upstream cache is disposable and separate from account and listening data.

use lfm_store::{CachedResponse, Store};
use rusqlite::Connection;

fn entry() -> CachedResponse {
    CachedResponse {
        body: b"<lfm/>".to_vec(),
        status: 200,
        content_type: "text/xml".into(),
        headers: String::new(),
        fetched_at: 10,
        expires_at: 20,
    }
}

#[tokio::test]
async fn cache_survives_restart_and_admin_counts_pages_in_both_databases() {
    let dir = tempfile::tempdir().unwrap();
    let main = dir.path().join("lfm.db");
    let cache = dir.path().join("lfm.db.cache");
    let store = Store::open_with_readers(&main, 1).unwrap();
    store.cache_put("artist", "xml", entry()).await.unwrap();
    drop(store);
    let reopened = Store::open_with_readers(&main, 1).unwrap();
    assert_eq!(
        reopened.cache_get("artist", "xml").await.unwrap(),
        Some(entry())
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(cache.metadata().unwrap().permissions().mode() & 0o077, 0);
    }
    let mut bytes = 0;
    for path in [&main, &cache] {
        let db = Connection::open(path).unwrap();
        let pragma = |name| db.pragma_query_one::<u64>(None, name).unwrap();
        bytes += (pragma("page_count") - pragma("freelist_count")) * pragma("page_size");
    }
    assert_eq!(reopened.database_bytes().await.unwrap(), bytes);
}

#[tokio::test]
async fn unrelated_database_is_never_replaced_or_used_as_a_cache() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("lfm.db");
    let cache = dir.path().join("lfm.db.cache");
    let other = Connection::open(&cache).unwrap();
    other.execute_batch("CREATE TABLE unrelated(id)").unwrap();
    drop(other);
    let before = std::fs::read(&cache).unwrap();
    let store = Store::open_with_readers(&path, 1).unwrap();
    store.cache_put("artist", "xml", entry()).await.unwrap();
    assert!(store.cache_get("artist", "xml").await.unwrap().is_none());
    assert_eq!(store.cache_purge(100).await.unwrap(), 0);
    assert_eq!(std::fs::read(&cache).unwrap(), before);
    store.ensure_user("alice").await.unwrap();
}

#[cfg(unix)]
#[test]
fn cache_never_follows_a_symlink() {
    let dir = tempfile::tempdir().unwrap();
    let empty = dir.path().join("other");
    std::fs::File::create(&empty).unwrap();
    std::os::unix::fs::symlink(&empty, dir.path().join("lfm.db.cache")).unwrap();
    let _store = Store::open_with_readers(&dir.path().join("lfm.db"), 1).unwrap();
    assert_eq!(empty.metadata().unwrap().len(), 0);
}

#[tokio::test]
async fn newer_cache_format_is_left_intact_and_disabled() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("lfm.db");
    let store = Store::open_with_readers(&path, 1).unwrap();
    store.cache_put("artist", "xml", entry()).await.unwrap();
    drop(store);
    let cache = Connection::open(dir.path().join("lfm.db.cache")).unwrap();
    cache.pragma_update(None, "user_version", 3).unwrap();
    let reopened = Store::open_with_readers(&path, 1).unwrap();
    assert!(reopened.cache_get("artist", "xml").await.unwrap().is_none());
    assert_eq!(reopened.cache_purge(100).await.unwrap(), 0);
    assert_eq!(
        cache.pragma_query_one::<u32>(None, "user_version").unwrap(),
        3
    );
    assert!(
        cache
            .prepare("SELECT 1 FROM upstream_cache")
            .unwrap()
            .exists([])
            .unwrap()
    );
}

#[tokio::test]
async fn cache_maintenance_reclaims_one_batch_even_on_a_quiet_tick() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_with_readers(&dir.path().join("lfm.db"), 1).unwrap();
    let cache = Connection::open(dir.path().join("lfm.db.cache")).unwrap();
    cache.execute_batch(
        "INSERT INTO upstream_cache(key,format,body,status,fetched_at,expires_at,content_type,headers)
         VALUES ('key','xml',zeroblob(3000000),200,0,10,'text/xml','')"
    ).unwrap();
    let pages = || cache.pragma_query_one::<u64>(None, "page_count").unwrap();
    let initial = pages();
    assert_eq!(store.cache_purge(20).await.unwrap(), 1);
    assert_eq!(pages(), initial - 256);
    assert_eq!(store.cache_purge(20).await.unwrap(), 0);
    assert_eq!(pages(), initial - 512);
}
