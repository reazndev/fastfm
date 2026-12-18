//! Replay recorded Last.fm requests through the HTTP router with a loopback upstream.

#[path = "../../api/tests/support/mod.rs"]
#[expect(
    dead_code,
    reason = "the HTTP suite shares the fixture store, not API unit assertions"
)]
mod support;

#[path = "compat/upstream.rs"]
mod upstream;

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use lfm_conformance::client::Target;
use lfm_conformance::diff::Category;
use lfm_conformance::ignore::Rules;
use lfm_conformance::{baseline, fixture, run};

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

#[tokio::test]
async fn recorded_http_responses_match_on_cold_and_warm_cache() -> Result {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cases = fixture::load(&root.join("fixtures"))?;
    let rules = Rules::load(&root.join("conformance/ignore.toml"))?;
    let path = root.join("conformance/expected-offline.txt");
    let listed = baseline::read(&path)?;
    let ids = cases.iter().map(fixture::Case::id).collect::<BTreeSet<_>>();
    assert_eq!(ids.len(), cases.len());
    assert!(
        listed.is_subset(&ids),
        "missing recorded cases: {:?}",
        listed.difference(&ids)
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://{}/2.0/", listener.local_addr()?);
    let dir = tempfile::tempdir()?;
    let config = lfm_mirror::Config::from_lookup(|key| match key {
        "LFM_DATA_DIR" => Some(dir.path().display().to_string()),
        "LFM_NOW" => Some(support::RECORDED.to_string()),
        "LFM_DEV_API_KEY" => Some(support::KEY.to_owned()),
        _ => None,
    })?;
    let app = lfm_mirror::App::new(support::store().await.0, &config).await?;
    let dispatcher = app.dispatcher.as_ref().clone();
    let (dispatcher, replay) = upstream::with_recordings(dispatcher, &cases).await?;
    let router = lfm_mirror::router(Arc::new(dispatcher));
    let server = tokio::spawn(async move { axum::serve(listener, router).await });
    let target = Target::new(&url, support::KEY)?;
    // Recordings of equivalent requests can differ. Fill cache keys in a stable order.
    let pace = run::Pace {
        concurrency: 1,
        ..run::Pace::default()
    };
    for pass in ["cold", "warm"] {
        let results = run::run(&target, &cases, &rules, pace).await;
        assert!(
            results
                .iter()
                .all(|r| !r.failing.contains_key(&Category::Transport))
        );
        let check = baseline::Check::new(&path, &listed, &results);
        let report = root.join(format!("target/lastfm-{pass}.json"));
        std::fs::create_dir_all(root.join("target"))?;
        std::fs::write(report, serde_json::to_vec_pretty(&results)?)?;
        replay.verify();
        assert!(!listed.is_empty());
        assert!(
            check.regressions.is_empty(),
            "{pass}: {:?}",
            check.regressions
        );
    }
    server.abort();
    Ok(())
}

#[test]
fn historical_baselines_still_have_recordings() -> Result {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for suffix in ["", "-multi"] {
        let fixtures = root.join(format!("fixtures{suffix}"));
        let mut dirs = vec![fixtures.clone()];
        if !suffix.is_empty() {
            dirs.clear();
            for entry in fixtures.read_dir()? {
                let dir = entry?.path();
                if dir.is_dir() {
                    dirs.push(dir);
                }
            }
        }
        let mut ids = BTreeSet::new();
        for dir in dirs {
            ids.extend(fixture::load(&dir)?.iter().map(fixture::Case::id));
        }
        let baseline = root.join(format!("conformance/expected{suffix}.txt"));
        let listed = baseline::read(&baseline)?;
        assert!(!listed.is_empty());
        assert!(
            listed.is_subset(&ids),
            "missing cases: {:?}",
            listed.difference(&ids)
        );
    }
    Ok(())
}
