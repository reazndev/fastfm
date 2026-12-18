//! Admission is atomic across concurrent requests and persists across restarts.
mod common;

use common::TestDb;
use lfm_store::Store;

#[tokio::test]
async fn rolling_limit_survives_restart_and_releases_only_expired_slots() {
    let db = TestDb::new();
    let account = db
        .store
        .create_account("listener", "hash", 0)
        .await
        .unwrap();
    let id = account.id;
    let reserve = || db.store.reserve_profile_lookup(id, 100, 2);
    let (a, b, c) = tokio::join!(reserve(), reserve(), reserve());
    let mut results = [a.unwrap(), b.unwrap(), c.unwrap()];
    results.sort();
    assert_eq!(results, [None, None, Some(3600)]);
    let path = db.path();
    drop(db.store);
    let reopened = Store::open_with_readers(&path, 1).unwrap();
    let attempt = |now| reopened.reserve_profile_lookup(id, now, 2);
    assert_eq!(attempt(3699).await.unwrap(), Some(1));
    assert_eq!(attempt(3700).await.unwrap(), None);
    assert_eq!(attempt(3750).await.unwrap(), None);
    assert_eq!(attempt(7300).await.unwrap(), None);
    assert_eq!(attempt(7301).await.unwrap(), Some(49));
}

#[tokio::test]
async fn upgrade_keeps_existing_instance_follows_separate_from_personal_lists() {
    let db = TestDb::new();
    let user = db.store.ensure_user("Public").await.unwrap();
    let account = db.store.create_account("admin", "hash", 0).await.unwrap();
    let id = user.0.to_string();
    db.store
        .set_setting(&format!("follow:{id}"), &id)
        .await
        .unwrap();
    let path = db.path();
    drop(db.store);
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch(
        "DROP TABLE profile_follows;
         DROP TABLE profile_attempts;
         PRAGMA user_version = 16;",
    )
    .unwrap();
    drop(conn);
    let store = Store::open_with_readers(&path, 1).unwrap();
    assert_eq!(store.tracked_names().await.unwrap(), ["Public"]);
    assert_eq!(
        store
            .tracked_profiles(Some(account.id))
            .await
            .unwrap()
            .len(),
        0
    );
    assert!(!store.track_profile(None, user, true).await.unwrap());
    assert!(
        store
            .track_profile(Some(account.id), user, true)
            .await
            .unwrap()
    );
    assert!(store.track_profile(None, user, false).await.unwrap());
    assert!(store.is_tracked(user).await.unwrap());
}
