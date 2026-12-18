//! Public mirrors stay independent of local accounts and write credentials.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests")]
mod support;

use serde_json::json;
use support::{Harness, mock::mount_profile};

const PATH: &str = "/app/api/admin/profiles";

#[tokio::test]
async fn tracking_imports_without_claiming_and_records_only_the_explicit_lookup() {
    let h = Harness::new().await;
    let admin = h.signup("owner").await;
    mount_profile(&h).await;
    let add = |name: &str| {
        h.call("POST", PATH)
            .cookie(&admin)
            .json(json!({"username": name}))
    };
    assert_eq!(add("../bad").send().await.status, 400);
    assert_eq!(add(" LfmAlice ").send().await.status, 201);
    assert_eq!(add("lfmalice").send().await.status, 409);
    let user = h.store.user_by_name("LfmAlice").await.unwrap().unwrap();
    assert!(h.sync.retry(user.id));
    assert_eq!(h.web.linked_users().await.unwrap(), ["LfmAlice"]);
    let get = || h.call("GET", PATH).cookie(&admin);
    assert_eq!(get().send().await.json[0]["username"], "LfmAlice");
    let report = h
        .call("GET", "/app/api/admin/accounts")
        .cookie(&admin)
        .send()
        .await
        .json;
    assert_eq!(report["accounts"].as_array().unwrap().len(), 1);
    assert_eq!(report["accounts"][0]["lastfmUser"], json!(null));
    assert_eq!(
        report["profileRequests"],
        json!([{"requester":"owner","profile":"LfmAlice","requests":1}])
    );
    let path = format!("{PATH}/{}", user.id.0);
    assert_eq!(
        h.call("DELETE", &path).cookie(&admin).send().await.status,
        204
    );
    assert_eq!(get().send().await.json, json!([]));
    assert!(!h.sync.retry(user.id));
    assert!(h.store.user(user.id).await.unwrap().is_some());
}

#[tokio::test]
async fn tracking_requires_admin_and_never_displaces_a_linked_owner() {
    let h = Harness::new().await;
    let admin = h.signup("owner").await;
    let member = h.signup("listener").await;
    mount_profile(&h).await;
    let body = json!({"username":"LfmAlice"});
    assert_eq!(h.call("GET", PATH).cookie(&member).send().await.status, 403);
    assert_eq!(
        h.call("POST", PATH)
            .cookie(&member)
            .json(body.clone())
            .send()
            .await
            .status,
        403
    );
    assert_eq!(
        h.call("POST", PATH)
            .cookie(&admin)
            .json(body.clone())
            .send()
            .await
            .status,
        201
    );
    assert_eq!(
        h.call("PUT", "/app/api/lastfm")
            .cookie(&admin)
            .json(body)
            .send()
            .await
            .status,
        200
    );
    let user = h.store.user_by_name("lfmalice").await.unwrap().unwrap();
    assert_eq!(h.web.linked_users().await.unwrap().len(), 1);
    let path = format!("{PATH}/{}", user.id.0);
    assert_eq!(
        h.call("DELETE", &path).cookie(&member).send().await.status,
        403
    );
    assert_eq!(
        h.call("DELETE", &path).cookie(&admin).send().await.status,
        204
    );
    assert!(h.sync.retry(user.id));
    assert_eq!(h.web.linked_users().await.unwrap(), ["LfmAlice"]);
}

#[tokio::test]
async fn unlink_leaves_the_public_mirror_running_and_own_reads_out_of_the_report() {
    let h = Harness::new().await;
    let admin = h.signup("owner").await;
    for (method, list, item) in [
        ("user.getTopArtists", "topartists", "artist"),
        ("user.getTopAlbums", "topalbums", "album"),
        ("user.getTopTracks", "toptracks", "track"),
    ] {
        let page = json!({ (list): { (item): [], "@attr": {
            "user": "LfmAlice", "page": "1", "perPage": "50", "totalPages": "0", "total": "0"
        }}});
        support::mock::mount_get(&h, method, &page.to_string()).await;
    }
    mount_profile(&h).await;
    let body = json!({"username": "LfmAlice"});
    let link = h
        .call("PUT", "/app/api/lastfm")
        .cookie(&admin)
        .json(body.clone())
        .send()
        .await;
    assert_eq!(link.status, 200);
    let tracked = h.call("POST", PATH).cookie(&admin).json(body).send().await;
    assert_eq!(tracked.status, 201);
    let report = h
        .call("GET", "/app/api/admin/accounts")
        .cookie(&admin)
        .send()
        .await;
    assert_eq!(report.json["profileRequests"], json!([]));
    let unlink = h
        .call("DELETE", "/app/api/lastfm")
        .cookie(&admin)
        .send()
        .await;
    assert_eq!(unlink.status, 204);
    assert_eq!(h.web.linked_users().await.unwrap(), ["LfmAlice"]);
    support::eventually(|| async {
        let rows = h.call("GET", PATH).cookie(&admin).send().await;
        rows.json[0]["import"]["status"] == "done"
    })
    .await;
    let user = h.store.user_by_name("LfmAlice").await.unwrap().unwrap();
    assert!(h.sync.retry(user.id));
}

const MINE: &str = "/app/api/profiles";

async fn member(h: &Harness, name: &str) -> (String, lfm_store::AccountId) {
    let cookie = h.signup(name).await;
    let account = h.store.account_by_name(name).await.unwrap().unwrap();
    h.store.approve_account(account.id).await.unwrap();
    (cookie, account.id)
}

async fn track(h: &Harness, cookie: &str, name: &str) -> support::Reply {
    h.call("POST", MINE)
        .cookie(cookie)
        .json(json!({"username": name}))
        .send()
        .await
}

#[tokio::test]
async fn lists_are_private_while_the_sync_job_is_shared() {
    let h = Harness::new().await;
    let admin = h.signup("owner").await;
    let (alice, _) = member(&h, "first").await;
    let (bob, bob_id) = member(&h, "second").await;
    mount_profile(&h).await;
    assert_eq!(track(&h, &alice, "LfmAlice").await.status, 201);
    let user = h.store.user_by_name("lfmalice").await.unwrap().unwrap();
    let path = format!("{MINE}/{}", user.id.0);
    assert_eq!(
        h.call("GET", MINE).cookie(&bob).send().await.json,
        json!([])
    );
    assert_eq!(
        h.call("DELETE", &path).cookie(&bob).send().await.status,
        404
    );
    assert_eq!(
        h.call("GET", PATH).cookie(&admin).send().await.json,
        json!([])
    );
    assert_eq!(track(&h, &bob, "lfmalice").await.status, 201);
    assert_eq!(h.sync.followed().len(), 1);
    assert_eq!(
        h.call("DELETE", &path).cookie(&alice).send().await.status,
        204
    );
    assert!(h.sync.retry(user.id));
    assert_eq!(h.web.linked_users().await.unwrap(), ["LfmAlice"]);
    let disable = format!("/app/api/admin/accounts/{}/disable", bob_id.0);
    assert_eq!(
        h.call("POST", &disable).cookie(&admin).send().await.status,
        204
    );
    assert!(!h.sync.retry(user.id));
    assert_eq!(h.web.linked_users().await.unwrap(), Vec::<String>::new());
    assert!(!h.store.is_tracked(user.id).await.unwrap());
    h.store.enable_account(bob_id).await.unwrap();
    assert_eq!(h.web.linked_users().await.unwrap(), ["LfmAlice"]);
    assert_eq!(
        h.call("DELETE", &path).cookie(&bob).send().await.status,
        204
    );
    assert!(!h.sync.retry(user.id));
    let report = h
        .call("GET", "/app/api/admin/accounts")
        .cookie(&admin)
        .send()
        .await;
    let rows = report.json["profileRequests"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert!(
        rows.iter()
            .any(|row| row["requester"] == "second" && row["requests"] == 1)
    );
}

#[tokio::test]
async fn member_attempts_are_limited_before_lookup_but_admins_and_removals_are_exempt() {
    let h = Harness::new().await;
    let admin = h.signup("owner").await;
    let (alice, _) = member(&h, "listener").await;
    mount_profile(&h).await;
    assert_eq!(track(&h, &alice, "LfmAlice").await.status, 201);
    for _ in 1..5 {
        assert_eq!(track(&h, &alice, "lfmalice").await.status, 409);
    }
    let blocked = track(&h, &alice, "unseen").await;
    assert_eq!((blocked.status, blocked.code()), (429, "rate_limited"));
    assert!(blocked.headers.contains_key("retry-after"));
    let link = h
        .call("PUT", "/app/api/lastfm")
        .cookie(&alice)
        .json(json!({"username":"unseen"}))
        .send()
        .await;
    assert_eq!(link.status, 429);
    assert!(
        !h.lastfm_calls("user.getInfo")
            .await
            .iter()
            .any(|q| q.get("user").is_some_and(|u| u == "unseen"))
    );
    let user = h.store.user_by_name("lfmalice").await.unwrap().unwrap();
    let path = format!("{MINE}/{}", user.id.0);
    assert_eq!(h.call("GET", MINE).cookie(&alice).send().await.status, 200);
    assert_eq!(
        h.call("DELETE", &path).cookie(&alice).send().await.status,
        204
    );
    for _ in 0..6 {
        assert_eq!(track(&h, &admin, "lfmalice").await.status, 201);
        assert_eq!(
            h.call("DELETE", &path).cookie(&admin).send().await.status,
            204
        );
    }
}

#[tokio::test]
async fn instance_removal_and_unlink_preserve_member_follows() {
    let h = Harness::new().await;
    let admin = h.signup("owner").await;
    let pending = h.signup("pending").await;
    assert_eq!(track(&h, &pending, "LfmAlice").await.status, 403);
    let (listener, _) = member(&h, "listener").await;
    mount_profile(&h).await;
    assert_eq!(track(&h, &listener, "LfmAlice").await.status, 201);
    let body = json!({"username":"LfmAlice"});
    assert_eq!(
        h.call("POST", PATH)
            .cookie(&admin)
            .json(body.clone())
            .send()
            .await
            .status,
        201
    );
    let user = h.store.user_by_name("lfmalice").await.unwrap().unwrap();
    let path = format!("{PATH}/{}", user.id.0);
    assert_eq!(
        h.call("DELETE", &path).cookie(&admin).send().await.status,
        204
    );
    assert!(h.sync.retry(user.id));
    assert_eq!(
        h.call("PUT", "/app/api/lastfm")
            .cookie(&admin)
            .json(body)
            .send()
            .await
            .status,
        200
    );
    assert_eq!(
        h.call("DELETE", "/app/api/lastfm")
            .cookie(&admin)
            .send()
            .await
            .status,
        204
    );
    assert!(h.sync.retry(user.id));
}
