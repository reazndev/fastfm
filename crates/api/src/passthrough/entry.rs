//! One cached Last.fm answer, as kept in memory, in the store and on the wire.

use std::time::Duration;

use bytes::Bytes;
use lfm_store::CachedResponse;
use lfm_upstream::RawResponse;

use crate::body::Body;

/// Last.fm's answer to one request: everything needed to replay it byte for byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub(crate) success: bool,
    /// The HTTP status.
    pub status: u16,
    /// The `Content-Type` header.
    pub content_type: String,
    /// Last.fm's `access-control-*` headers, in the order received.
    pub headers: Vec<(String, String)>,
    /// The body, without a JSONP wrapper, tagged by its hash.
    pub body: Body,
    /// When the answer was fetched, in Unix seconds.
    pub fetched_at: i64,
    /// When it goes stale, in Unix seconds.
    pub expires_at: i64,
}

impl Entry {
    /// Keeps `response`, fresh for `ttl` from `now`.
    pub(crate) fn from_response(
        response: RawResponse,
        now: i64,
        ttl: Duration,
        success: bool,
    ) -> Self {
        let headers = response
            .headers
            .iter()
            .filter(|(name, _)| name.as_str().starts_with("access-control-"))
            .filter_map(|(name, value)| Some((name.as_str().to_owned(), value.to_str().ok()?)))
            .map(|(name, value)| (name, value.to_owned()))
            .collect();
        let ttl = i64::try_from(ttl.as_secs()).unwrap_or(i64::MAX);
        Self {
            success,
            status: response.status,
            content_type: response.content_type.unwrap_or_default(),
            headers,
            body: Body::hashed(response.body),
            fetched_at: now,
            expires_at: now.saturating_add(ttl),
        }
    }

    pub(crate) fn credential_error(&self) -> bool {
        !self.success
            && lfm_upstream::detect_error(self.body.bytes())
                .is_some_and(|error| matches!(error.code, 4 | 10 | 26))
    }

    /// Whether the entry is still fresh at `now`.
    #[must_use]
    pub fn is_fresh(&self, now: i64) -> bool {
        now < self.expires_at
    }

    /// The bytes the entry takes in memory, for the cache's size bound.
    pub(crate) fn weight(&self) -> u32 {
        self.body.weight().saturating_add(256)
    }
}

impl From<CachedResponse> for Entry {
    fn from(cached: CachedResponse) -> Self {
        let headers = cached
            .headers
            .lines()
            .filter_map(|line| line.split_once(": "))
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
        Self {
            success: cached.status == 200 && lfm_upstream::detect_error(&cached.body).is_none(),
            status: cached.status,
            content_type: cached.content_type,
            headers,
            body: Body::hashed(Bytes::from(cached.body)),
            fetched_at: cached.fetched_at,
            expires_at: cached.expires_at,
        }
    }
}

impl From<&Entry> for CachedResponse {
    fn from(entry: &Entry) -> Self {
        let headers: Vec<String> = entry
            .headers
            .iter()
            .map(|(name, value)| format!("{name}: {value}"))
            .collect();
        Self {
            body: entry.body.to_vec(),
            status: entry.status,
            content_type: entry.content_type.clone(),
            headers: headers.join("\n"),
            fetched_at: entry.fetched_at,
            expires_at: entry.expires_at,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_the_store_round_trip() {
        let entry = Entry {
            success: true,
            status: 200,
            content_type: "application/json; charset=UTF-8".into(),
            headers: vec![
                ("access-control-allow-origin".into(), "*".into()),
                (
                    "access-control-allow-methods".into(),
                    "POST, GET, OPTIONS".into(),
                ),
            ],
            body: Body::hashed(Bytes::from_static(b"{}")),
            fetched_at: 1,
            expires_at: 2,
        };
        assert_eq!(Entry::from(CachedResponse::from(&entry)), entry);
    }
}
