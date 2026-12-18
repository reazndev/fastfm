//! Replay only recorded requests that the mirror should forward.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use axum::Router;
use axum::extract::{RawQuery, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use lfm_api::{Dispatcher, Passthrough, methods, passthrough};
use lfm_conformance::fixture::{Case, HttpMethod, REDACTED, Recorded};
use lfm_upstream::{ApiKey, Client, ClientConfig, RetryPolicy};
use tokio::task::JoinHandle;

const POOL_KEY: &str = "offline-upstream";

type Params = Vec<(String, String)>;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Default)]
struct Recordings {
    replies: BTreeMap<Params, Recorded>,
    unexpected: Mutex<Vec<Params>>,
}

pub(super) struct Replay {
    server: JoinHandle<std::io::Result<()>>,
    cases: Arc<Recordings>,
}

impl Drop for Replay {
    fn drop(&mut self) {
        self.server.abort();
    }
}

impl Replay {
    pub(super) fn verify(&self) {
        let missed = self
            .cases
            .unexpected
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        assert!(
            missed.is_empty(),
            "unrecorded outbound requests: {missed:?}"
        );
    }
}

pub(super) async fn with_recordings(
    dispatcher: Dispatcher,
    cases: &[Case],
) -> Result<(Dispatcher, Replay)> {
    let store = dispatcher.services().store.clone();
    let local = methods::registry();
    let mut recordings = Recordings::default();
    for case in cases {
        if case.http_method != HttpMethod::Get || passthrough::forwarded(&case.method).is_none() {
            continue;
        }
        if local.get(&case.method).is_some() {
            let Some((_, user)) = case.params.iter().find(|(key, _)| key == "user") else {
                continue;
            };
            // Never let the mock stand in for a mirrored user's charts or history.
            if store.user_by_name(user).await?.is_some() {
                continue;
            }
        }
        let mut params = case.params.clone();
        let Some((_, key)) = params
            .iter_mut()
            .find(|(k, v)| k == "api_key" && v == REDACTED)
        else {
            continue;
        };
        *key = POOL_KEY.into();
        params.sort_unstable();
        let old = recordings.replies.insert(params, case.expected.clone());
        assert!(old.is_none(), "ambiguous recording for {}", case.id());
    }
    let cases = Arc::new(recordings);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let config = ClientConfig::new([ApiKey::new(POOL_KEY)])
        .base_url(format!("http://{}/2.0/", listener.local_addr()?))
        .requests_per_second(1_000_u32.try_into()?)
        .retry(RetryPolicy {
            max_attempts: 1,
            ..RetryPolicy::default()
        });
    let passthrough = Passthrough::new(store, Arc::new(Client::new(config)?)).miss_rate(1_000.0);
    let router = Router::new()
        .route("/2.0/", get(replay))
        .with_state(Arc::clone(&cases));
    let server = tokio::spawn(async move { axum::serve(listener, router).await });
    Ok((
        dispatcher.with_passthrough(passthrough),
        Replay { server, cases },
    ))
}

async fn replay(State(cases): State<Arc<Recordings>>, RawQuery(query): RawQuery) -> Response {
    let mut params: Params = form_urlencoded::parse(query.unwrap_or_default().as_bytes())
        .into_owned()
        .collect();
    params.sort_unstable();
    let Some(recording) = cases.replies.get(&params) else {
        cases
            .unexpected
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(params);
        return StatusCode::NOT_FOUND.into_response();
    };
    let mut reply = Response::builder().status(recording.status);
    for (name, value) in &recording.headers {
        if name == "content-type" || name.starts_with("access-control-") {
            reply = reply.header(name, value);
        }
    }
    reply
        .body(recording.body.clone().into())
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}
