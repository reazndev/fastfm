//! Read pending and persisted request totals through the admin endpoints.

mod support;

use support::Harness;

#[tokio::test]
async fn pending_reads_and_saved_rows_share_a_paginated_admin_report() {
    let h = Harness::new().await;
    let admin = h.signup("owner").await;
    let member = h.signup("member").await;
    let id = h.store.account_by_name("owner").await.unwrap().unwrap().id;
    let now = i64::try_from(lfm_api::clock::system_now()).unwrap();
    h.store.link_lastfm(id, Some("Mine".into())).await.unwrap();
    h.store.note_profile_read(id, "Guest", now);
    h.store.note_traffic(id, now, 42, 400);
    h.store.flush_key_usage().await.unwrap();
    h.store.note_profile_read(id, "GUEST", now);
    h.store.note_traffic(id, now, 10, 120);
    h.store.note_profile_read(id, "mine", now);
    h.store.note_profile_read(id, "past", now - 31 * 86400);
    for index in 0..50 {
        h.store
            .note_profile_read(id, &format!("user{index:02}"), now);
    }
    let page = || h.call("GET", "/app/api/admin/profile-requests?offset=50");
    assert_eq!(page().cookie(&member).send().await.status, 403);
    let first = || h.call("GET", "/app/api/admin/accounts").cookie(&admin);
    let report = first().send().await.json;
    let rows = report.get("profileRequests").unwrap().as_array().unwrap();
    assert_eq!(rows.len(), 50);
    assert_eq!(rows.first().unwrap().get("requests").unwrap(), 2);
    assert_eq!(report.get("nextOffset").unwrap(), 50);
    let last = page().cookie(&admin).send().await.json;
    let tail = last.get("profileRequests").unwrap().as_array().unwrap();
    assert_eq!(tail.len(), 1);
    assert_eq!(tail.first().unwrap().get("profile").unwrap(), "user49");
    assert!(last.get("nextOffset").unwrap().is_null());
    h.store.flush_key_usage().await.unwrap();
    assert_eq!(
        first().send().await.json.get("accounts"),
        report.get("accounts")
    );
}
