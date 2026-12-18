//! Every local method replayed against the recorded Last.fm fixtures, in XML and JSON.
//!
//! The store holds the newest 1000 scrobbles of the fixture user, so whatever only depends on
//! that window (ranges, 7-day lists, weekly charts, loved tracks) must match byte for byte. For
//! requests over the whole history, the edit closures swap the history's totals for ours.
#![allow(clippy::unwrap_used, reason = "tests")]

mod support;

use lfm_api::Dispatcher;
use support::{KEY, assert_replays, dispatcher, same, store};

/// Replaces each `(recorded, ours)` value in both JSON (`"name":"v"`) and XML (`name="v"`,
/// `<name>v</name>`) spellings.
fn swap(pairs: &[(&str, &str, &str)]) -> impl Fn(&str) -> String + use<> {
    let pairs: Vec<(String, String, String)> = pairs
        .iter()
        .map(|(name, from, to)| ((*name).to_owned(), (*from).to_owned(), (*to).to_owned()))
        .collect();
    move |body| {
        pairs
            .iter()
            .fold(body.to_owned(), |body, (name, from, to)| {
                body.replace(
                    &format!("\"{name}\":\"{from}\""),
                    &format!("\"{name}\":\"{to}\""),
                )
                .replace(&format!("{name}=\"{from}\""), &format!("{name}=\"{to}\""))
                .replace(&format!("<{name}>{from}<"), &format!("<{name}>{to}<"))
            })
    }
}

async fn fixture_store() -> Dispatcher {
    dispatcher(store().await.0)
}

const RECENT: &str = "user.getRecentTracks";

#[tokio::test]
async fn recent_tracks_in_ranges_match_exactly() {
    let d = fixture_store().await;
    for variant in [
        "range-day",
        "range-day-extended-1",
        "range-from-at-scrobble",
        "range-from-equals-to",
        "range-one-scrobble",
        "range-to-at-scrobble",
        "range-zero-scrobbles",
        "from-only",
    ] {
        assert_replays(&d, RECENT, variant, same).await;
    }
}

#[tokio::test]
async fn recent_tracks_pages_match_but_for_the_history_size() {
    let d = fixture_store().await;
    let total = ("total", "160643", "1000");
    let cases: [(&str, &str, &str); 12] = [
        ("default", "3213", "20"),
        ("limit-50", "3213", "20"),
        ("extended-0", "3213", "20"),
        ("extended-1", "3213", "20"),
        ("page-2", "3213", "20"),
        ("error-page-out-of-range", "3213", "20"),
        ("limit-1", "160643", "1000"),
        ("limit-200", "804", "5"),
        ("extended-1-limit-200", "804", "5"),
        ("limit-1000", "161", "1"),
        ("jsonp-callback", "80322", "500"),
        ("post-limit-2", "80322", "500"),
    ];
    for (variant, pages, ours) in cases {
        let edit = swap(&[("totalPages", pages, ours), total]);
        assert_replays(&d, RECENT, variant, edit).await;
    }
}

#[tokio::test]
async fn recent_tracks_errors() {
    let d = fixture_store().await;
    for variant in [
        "limit-0",
        "page-0",
        "error-missing-user",
        "error-unknown-user",
    ] {
        assert_replays(&d, RECENT, variant, same).await;
    }
}

#[tokio::test]
async fn seven_day_top_lists_match_exactly() {
    let d = fixture_store().await;
    for method in [
        "user.getTopArtists",
        "user.getTopAlbums",
        "user.getTopTracks",
    ] {
        for variant in ["period-7day", "period-7day-limit-1"] {
            assert_replays(&d, method, variant, same).await;
        }
    }
}

#[tokio::test]
async fn top_list_past_the_end_and_unknown_user() {
    let (store, user) = store().await;
    let artists = store.user(user).await.unwrap().unwrap().stats.artists;
    let d = dispatcher(store);
    let pages = artists.div_ceil(50).to_string();
    let artists = artists.to_string();
    let edit = swap(&[("totalPages", "81", &pages), ("total", "4046", &artists)]);
    let method = "user.getTopArtists";
    assert_replays(&d, method, "error-page-out-of-range", edit).await;
    assert_replays(&d, method, "error-unknown-user", same).await;
}

/// Album charts show the album's own artist MBID, which recent tracks do not carry; for this
/// album Last.fm has none although the artist has one. The store shows the artist's.
fn album_artist_mbid(body: &str) -> String {
    let cranberries = "The Cranberries";
    let mbid = "c98d40fd-f6cf-4b26-883e-eaa515ee2851";
    body.replace(
        &format!(r##"{{"mbid":"","#text":"{cranberries}"}},"mbid":"","url""##),
        &format!(r##"{{"mbid":"{mbid}","#text":"{cranberries}"}},"mbid":"","url""##),
    )
    .replace(
        &format!("<artist mbid=\"\">{cranberries}</artist>\n      <name>Everybody"),
        &format!("<artist mbid=\"{mbid}\">{cranberries}</artist>\n      <name>Everybody"),
    )
}

#[tokio::test]
async fn weekly_charts_match_exactly() {
    let d = fixture_store().await;
    for method in [
        "user.getWeeklyArtistChart",
        "user.getWeeklyAlbumChart",
        "user.getWeeklyTrackChart",
    ] {
        for variant in ["limit-1", "range-not-on-week-grid", "range-oldest"] {
            assert_replays(&d, method, variant, album_artist_mbid).await;
        }
    }
    // Last.fm's artist and album charts of these weeks count a few plays under a corrected artist
    // (`Berlioz` as `Hector Berlioz`) or an album artist (`Various Artists`) that recent tracks
    // do not show, so only the track charts can match whole.
    for variant in ["default", "range-latest"] {
        assert_replays(&d, "user.getWeeklyTrackChart", variant, same).await;
    }
    assert_replays(&d, "user.getWeeklyArtistChart", "error-unknown-user", same).await;
}

#[tokio::test]
async fn weekly_chart_list_matches_exactly() {
    let d = fixture_store().await;
    assert_replays(&d, "user.getWeeklyChartList", "default", same).await;
}

#[tokio::test]
async fn weekly_chart_list_sends_the_extra_cors_header_in_both_formats() {
    let d = fixture_store().await;
    for format in ["json", "xml"] {
        let params = support::recorded("user.getWeeklyChartList", "default", format).params;
        let reply = d.dispatch(&params).await;
        assert_eq!(reply.headers.len(), 1, "{format}");
    }
}

#[tokio::test]
async fn user_info_matches_but_for_the_counts() {
    let (store, user) = store().await;
    let stats = store.user(user).await.unwrap().unwrap().stats;
    let d = dispatcher(store);
    let counts = [
        stats.playcount.to_string(),
        stats.artists.to_string(),
        stats.albums.to_string(),
        stats.tracks.to_string(),
    ];
    let edit = swap(&[
        ("playcount", "160643", &counts[0]),
        ("artist_count", "4046", &counts[1]),
        ("album_count", "6198", &counts[2]),
        ("track_count", "15477", &counts[3]),
    ]);
    for variant in ["default", "user-uppercase", "jsonp-callback", "post"] {
        assert_replays(&d, "user.getInfo", variant, &edit).await;
    }
    for variant in ["error-missing-user", "error-unknown-user"] {
        assert_replays(&d, "user.getInfo", variant, same).await;
    }
}

#[tokio::test]
async fn loved_tracks_match_exactly() {
    let d = fixture_store().await;
    for variant in [
        "default",
        "limit-1",
        "limit-50",
        "limit-200",
        "page-2",
        "page-last",
        "error-page-out-of-range",
    ] {
        assert_replays(&d, "user.getLovedTracks", variant, same).await;
    }
}

async fn call(d: &Dispatcher, query: &[(&str, &str)]) -> String {
    let params = query
        .iter()
        .fold(lfm_core::Params::new().with("api_key", KEY), |p, (k, v)| {
            p.with(*k, *v)
        });
    String::from_utf8(d.dispatch(&params).await.body.to_vec()).unwrap()
}

#[tokio::test]
async fn library_echoes_the_requested_name_and_collapses_one_artist() {
    let d = fixture_store().await;
    let base = [("method", "library.getArtists"), ("user", "SYNTIIIX")];
    let one = call(&d, &[base[0], base[1], ("format", "json"), ("limit", "1")]).await;
    assert!(one.starts_with(r#"{"artists":{"artist":{"tagcount":"0","image":[{"size":"small""#));
    assert!(
        one.contains(r#""@attr":{"user":"SYNTIIIX","totalPages":"#),
        "{one}"
    );
    let two = call(&d, &[base[0], base[1], ("format", "json"), ("limit", "2")]).await;
    assert!(
        two.starts_with(r#"{"artists":{"artist":[{"tagcount""#),
        "{two}"
    );
    let xml = call(&d, &[base[0], base[1], ("limit", "1")]).await;
    assert!(
        xml.contains("  <artists user=\"SYNTIIIX\" page=\"1\" perPage=\"1\""),
        "{xml}"
    );
    assert!(xml.contains("      <tagcount>0</tagcount>\n"), "{xml}");
    let past = call(&d, &[base[0], base[1], ("page", "9999")]).await;
    assert!(past.contains("perPage=\"50\" totalPages="), "{past}");
    assert!(past.ends_with(" />\n</lfm>\n"), "{past}");
}

#[tokio::test]
async fn library_lists_the_same_artists_as_overall_top_artists() {
    let d = fixture_store().await;
    let top = call(
        &d,
        &[("method", "user.getTopArtists"), ("user", "syntiiix")],
    )
    .await;
    let library = call(
        &d,
        &[("method", "library.getArtists"), ("user", "syntiiix")],
    )
    .await;
    let names = |body: &str| -> Vec<String> {
        body.lines()
            .filter(|line| line.starts_with("      <name>"))
            .map(str::to_owned)
            .collect()
    };
    assert_eq!(names(&top).len(), 50);
    assert_eq!(names(&top), names(&library));
}

#[tokio::test]
async fn cached_reply_is_dropped_when_the_user_changes() {
    let (store, user) = store().await;
    let d = dispatcher(store.clone());
    let query = [("method", "user.getLovedTracks"), ("user", "syntiiix")];
    let before = call(&d, &query).await;
    assert_eq!(call(&d, &query).await, before);
    store
        .unlove(user, "iluvmsj", "Love is suicidal ft. d4vd & SSJ Twiin")
        .await
        .unwrap();
    let after = call(&d, &query).await;
    assert!(
        before.contains("total=\"34\"") && after.contains("total=\"33\""),
        "{after}"
    );
}

#[tokio::test]
async fn bulk_raises_the_recent_tracks_limit_and_nothing_else() {
    let d = fixture_store().await;
    let base = [("method", RECENT), ("user", "syntiiix")];
    let plain = call(&d, &[base[0], base[1], ("limit", "1001")]).await;
    assert!(
        plain.contains("<error code=\"6\">limit param out of bounds (1-1000)</error>"),
        "{plain}"
    );
    let bulk = [base[0], base[1], ("limit", "5000"), ("bulk", "1")];
    let all = call(&d, &bulk).await;
    assert!(all.contains("perPage=\"5000\" totalPages=\"1\""), "{all}");
    assert_eq!(all.matches("<track>").count(), 1000);
    let too_many = call(&d, &[base[0], base[1], ("limit", "10001"), ("bulk", "1")]).await;
    assert!(
        too_many.contains("limit param out of bounds (1-10000)"),
        "{too_many}"
    );
}

#[tokio::test]
async fn export_streams_the_whole_history_newest_first() {
    let d = fixture_store().await;
    let params = |user: &str| {
        lfm_core::Params::new()
            .with("api_key", KEY)
            .with("user", user)
    };
    let mut export = d.export(&params("SYNTIIIX")).await.unwrap();
    let mut lines = Vec::new();
    while let Some(chunk) = export.next_chunk().await {
        let chunk = String::from_utf8(chunk.unwrap().to_vec()).unwrap();
        lines.extend(chunk.lines().map(str::to_owned));
    }
    assert_eq!(lines.len(), 1000);
    let rows: Vec<serde_json::Value> = lines
        .iter()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let first = rows.first().unwrap();
    for field in ["artist", "album", "track", "artist_mbid", "image"] {
        assert!(first[field].is_string(), "{field}: {first}");
    }
    assert!(first["uts"].as_i64().unwrap() >= rows.last().unwrap()["uts"].as_i64().unwrap());
    let unknown = d.export(&params("nobody")).await.unwrap_err();
    assert_eq!(unknown.status, 404);
    let keyless = lfm_core::Params::new().with("user", "syntiiix");
    assert_eq!(d.export(&keyless).await.unwrap_err().status, 400);
}

fn dispatcher_at(d: &Dispatcher, now: u64) -> Dispatcher {
    let mut services = d.services().clone();
    services.clock = lfm_api::Clock::Fixed(now);
    Dispatcher::new(lfm_api::methods::registry(), services)
}

#[tokio::test]
async fn weekly_cache_tracks_sunday_noon_and_the_default_range_at_midnight() {
    let d = fixture_store().await;
    let sunday = 1_108_296_000 + 604_800;
    let midnight = sunday + 43_200;
    for format in ["xml", "json"] {
        let base = lfm_core::Params::new()
            .with("api_key", KEY)
            .with("user", "syntiiix")
            .with("format", format);
        for (method, boundary) in [
            ("user.getWeeklyChartList", sunday),
            ("user.getWeeklyTrackChart", midnight),
            ("user.getWeeklyAlbumChart", midnight),
            ("user.getWeeklyArtistChart", midnight),
        ] {
            let request = base.clone().with("method", method);
            let before = dispatcher_at(&d, boundary - 1).dispatch(&request).await;
            let after = dispatcher_at(&d, boundary).dispatch(&request).await;
            assert_eq!((before.status, after.status), (200, 200));
            assert_ne!(before.body.bytes(), after.body.bytes(), "{method}");
            let tag = |reply: &lfm_api::Reply| reply.body.etag(lfm_api::Encoding::Identity);
            assert_ne!(tag(&before), tag(&after));
            assert_eq!(
                tag(&after),
                tag(&dispatcher_at(&d, boundary + 1).dispatch(&request).await)
            );
        }
        let fixed = base
            .with("method", "user.getWeeklyTrackChart")
            .with("from", "1")
            .with("to", "2");
        let tag = |reply: lfm_api::Reply| reply.body.etag(lfm_api::Encoding::Identity);
        assert_eq!(
            tag(dispatcher_at(&d, midnight - 1).dispatch(&fixed).await),
            tag(dispatcher_at(&d, midnight).dispatch(&fixed).await)
        );
    }
}

fn play(uts: i64, track: &str) -> lfm_store::Scrobble {
    lfm_store::Scrobble {
        artist: lfm_store::Named::new("Artist"),
        track: lfm_store::Named::new(track),
        uts,
        ..Default::default()
    }
}

#[tokio::test]
async fn rolling_charts_drop_a_play_as_soon_as_it_leaves_the_window() {
    let db = lfm_store::Store::open_in_memory().unwrap();
    let user = db.ensure_user("alice").await.unwrap();
    db.append_scrobbles(user, vec![play(101, "song")])
        .await
        .unwrap();
    let d = dispatcher(db);
    for method in ["user.getTopArtists", "user.getTopTracks"] {
        let request = lfm_core::Params::new()
            .with("method", method)
            .with("user", "alice")
            .with("period", "7day")
            .with("api_key", KEY);
        let end = 101 + 604_800;
        let before = dispatcher_at(&d, end).dispatch(&request).await;
        let after = dispatcher_at(&d, end + 1).dispatch(&request).await;
        assert!(String::from_utf8_lossy(&before.body).contains("total=\"1\""));
        assert!(String::from_utf8_lossy(&after.body).contains("total=\"0\""));
    }
}

#[tokio::test]
async fn export_resumes_within_a_second_and_rejects_a_changed_history() {
    use lfm_store::{Store, StoreError, TimeRange};
    let db = Store::open_in_memory().unwrap();
    let user = db.ensure_user("alice").await.unwrap();
    let mut plays = vec![play(50, "oldest"), play(51, "first")];
    plays.extend(vec![play(51, "repeat"); 5000]);
    plays.push(play(52, "excluded"));
    db.replace_window(user, TimeRange::ALL, plays)
        .await
        .unwrap();
    let d = dispatcher(db.clone());
    let params = lfm_core::Params::new()
        .with("api_key", KEY)
        .with("user", "alice")
        .with("from", "50")
        .with("to", "52");
    let mut export = d.export(&params).await.unwrap();
    let first = export.next_chunk().await.unwrap().unwrap();
    let text = String::from_utf8_lossy(&first);
    assert_eq!(text.lines().count(), 5000);
    assert_eq!(text.matches("\"track\":\"repeat\"").count(), 5000);
    db.ensure_user("bob").await.unwrap();
    let last = export.next_chunk().await.unwrap().unwrap();
    let text = String::from_utf8_lossy(&last);
    assert_eq!(text.lines().count(), 2);
    assert!(text.lines().next().unwrap().contains("\"track\":\"first\""));
    assert!(
        text.lines()
            .last()
            .unwrap()
            .contains("\"track\":\"oldest\"")
    );
    assert!(export.next_chunk().await.is_none());

    let mut export = d.export(&params).await.unwrap();
    assert!(export.next_chunk().await.unwrap().is_ok());
    db.replace_window(user, TimeRange::new(50, 51), vec![play(50, "corrected")])
        .await
        .unwrap();
    assert!(matches!(
        export.next_chunk().await,
        Some(Err(StoreError::HistoryChanged))
    ));
    assert!(export.next_chunk().await.is_none());
}
