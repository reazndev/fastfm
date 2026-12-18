//! Compare independent renders with a shared dispatcher while another user imports plays.

use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use lfm_api::Dispatcher;
use lfm_core::Params;
use lfm_store::{Named, Scrobble, UserId};
use tokio::sync::Barrier;
use tokio::task::JoinSet;

const CLIENTS: usize = 32;
const WAVES: i64 = 32;

pub(super) async fn run(d: &Dispatcher, user: &str) {
    let request = Params::new()
        .with("method", "user.getRecentTracks")
        .with("user", user)
        .with("api_key", super::KEY)
        .with("format", "json")
        .with("limit", "200");
    let importer = d
        .services()
        .store
        .ensure_user("bench-import")
        .await
        .expect("import user");
    let warm = d.dispatch(&request).await;
    assert_eq!(warm.status, 200);
    let mut isolated = Vec::new();
    let mut shared = Vec::new();
    for wave in 0..WAVES {
        for index in 0..2 {
            let same = (wave + index) % 2 == 0;
            let batch = 2 * wave + index;
            let clients = (0..CLIENTS).map(|_| {
                if same {
                    d.clone()
                } else {
                    Dispatcher::new(lfm_api::methods::registry(), d.services().clone())
                }
            });
            let samples = burst(clients, &request, importer, batch).await;
            let dest = if same { &mut shared } else { &mut isolated };
            dest.extend(samples);
        }
    }
    for (label, mut times) in [("isolated", isolated), ("shared", shared)] {
        times.sort_unstable();
        let at = |q| {
            times
                .get(times.len() * q / 100)
                .copied()
                .unwrap_or_default()
        };
        super::report(
            label,
            "32 simultaneous recent reads during imports",
            Some((at(50), at(99), warm.body.len())),
        );
    }
}

async fn burst(
    clients: impl Iterator<Item = Dispatcher>,
    request: &Params,
    importer: UserId,
    batch: i64,
) -> Vec<Duration> {
    let mut tasks = JoinSet::new();
    let start = Arc::new(OnceLock::new());
    let gate = Arc::new(Barrier::new(CLIENTS + 1));
    for (i, client) in clients.enumerate() {
        if i == 0 {
            let store = client.services().store.clone();
            let gate = Arc::clone(&gate);
            tasks.spawn(async move {
                let plays = (0..250)
                    .map(|n| Scrobble {
                        uts: 1_600_000_000 + 250 * batch + n,
                        artist: Named::new("Benchmark"),
                        track: Named::new(format!("Track {n}")),
                        ..Scrobble::default()
                    })
                    .collect();
                gate.wait().await;
                store
                    .append_scrobbles(importer, plays)
                    .await
                    .expect("append plays");
                None
            });
        }
        let gate = Arc::clone(&gate);
        let start = Arc::clone(&start);
        let request = request.clone();
        tasks.spawn(async move {
            gate.wait().await;
            let start = start.get_or_init(Instant::now);
            let reply = client.dispatch(&request).await;
            assert_eq!(reply.status, 200);
            Some(start.elapsed())
        });
    }
    tasks.join_all().await.into_iter().flatten().collect()
}
