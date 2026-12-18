//! Daily totals for API traffic and successful reads of other Last.fm profiles.

use std::collections::HashMap;
use std::sync::PoisonError;

use rusqlite::{Transaction, params};

use crate::buckets::day_of;
use crate::queue::JobKind;
use crate::{AccountId, Result, Store};

#[derive(Debug, Default, Clone)]
pub(crate) struct RequestBatch {
    profiles: HashMap<(i64, AccountId, String), u64>,
    traffic: HashMap<(i64, AccountId), Traffic>,
}

/// API traffic attributed to the owner of an admitted key.
#[derive(Debug, Default, Clone, Copy)]
pub struct Traffic {
    /// Requests including errors after admission.
    pub requests: u64,
    /// Query string and request body bytes.
    pub ingress: u64,
    /// Encoded response body bytes.
    pub egress: u64,
}

impl std::ops::AddAssign for Traffic {
    fn add_assign(&mut self, other: Self) {
        self.requests += other.requests;
        self.ingress += other.ingress;
        self.egress += other.egress;
    }
}

impl RequestBatch {
    pub(crate) fn restore(&mut self, failed: Self) {
        for (key, count) in failed.profiles {
            *self.profiles.entry(key).or_default() += count;
        }
        for (key, data) in failed.traffic {
            *self.traffic.entry(key).or_default() += data;
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.profiles.is_empty() && self.traffic.is_empty()
    }
}

/// One requester and profile over the last 30 UTC dates.
#[derive(Debug)]
pub struct ProfileRequests {
    /// Local account name.
    pub requester: String,
    /// Requested Last.fm username.
    pub profile: String,
    /// Successful requests.
    pub requests: u64,
}

fn oldest(now: i64) -> i64 {
    day_of(now) - 29
}

/// Names accepted for profile tracking and request reports.
#[must_use]
pub fn valid_profile_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

impl Store {
    /// Records payload sizes without retaining URLs, keys or bodies.
    pub fn note_traffic(&self, account: AccountId, now: i64, ingress: u64, egress: u64) {
        if account.0 <= 0 {
            return;
        }
        let mut batch = self
            .requests()
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let total = batch.traffic.entry((day_of(now), account)).or_default();
        total.requests += 1;
        total.ingress += ingress;
        total.egress += egress;
    }

    /// Per-account totals for the same UTC dates as the profile report.
    pub async fn traffic(&self, now: i64) -> Result<HashMap<AccountId, Traffic>> {
        let store = self.clone();
        self.read(move |conn| {
            let pending = store.usage_snapshot(conn, |batch| batch.traffic.clone())?;
            let mut stmt = conn.prepare_cached(
                "SELECT account_id, sum(requests), sum(ingress), sum(egress)
                 FROM api_traffic WHERE day BETWEEN ?1 AND ?2 GROUP BY account_id",
            )?;
            let rows = stmt.query_map(params![oldest(now), day_of(now)], |row| {
                Ok((
                    row.get(0)?,
                    Traffic {
                        requests: row.get(1)?,
                        ingress: row.get(2)?,
                        egress: row.get(3)?,
                    },
                ))
            })?;
            let mut totals = rows.collect::<rusqlite::Result<HashMap<_, _>>>()?;
            for ((day, account), traffic) in &pending {
                if (oldest(now)..=day_of(now)).contains(day) {
                    *totals.entry(*account).or_default() += *traffic;
                }
            }
            Ok(totals)
        })
        .await
    }

    /// Counts a successful profile read without a database round trip.
    pub fn note_profile_read(&self, account: AccountId, profile: &str, now: i64) {
        let name = profile.trim();
        if account.0 <= 0 || !valid_profile_name(name) {
            return;
        }
        let mut batch = self
            .requests()
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *batch
            .profiles
            .entry((day_of(now), account, name.to_owned()))
            .or_default() += 1;
    }

    /// Reads across accounts, most frequent first.
    pub async fn profile_requests(&self, now: i64) -> Result<Vec<ProfileRequests>> {
        self.profile_page(now, 0, u32::MAX).await
    }

    /// One page of the profile report with unflushed reads included.
    pub async fn profile_page(
        &self,
        now: i64,
        offset: u32,
        limit: u32,
    ) -> Result<Vec<ProfileRequests>> {
        let store = self.clone();
        self.read(move |conn| {
            let pending = store.usage_snapshot(conn, |batch| batch.profiles.clone())?;
            let rows: Vec<_> = pending
                .into_iter()
                .filter(|((day, _, _), _)| (oldest(now)..=day_of(now)).contains(day))
                .map(|((_, account, profile), count)| (account.0, profile, count))
                .collect();
            let json = serde_json::to_string(&rows)
                .map_err(|err| crate::StoreError::InvalidValue(err.to_string()))?;
            let mut stmt = conn.prepare_cached(
                "WITH reads(account_id, profile, requests) AS (
                    SELECT account_id, profile, requests FROM profile_requests
                    WHERE day BETWEEN ?1 AND ?2
                    UNION ALL
                    SELECT value ->> 0, value ->> 1, value ->> 2 FROM json_each(?3)
                 )
                 SELECT a.name, r.profile, sum(r.requests) AS total
                 FROM reads r JOIN accounts a ON a.id = r.account_id
                 WHERE r.profile IS NOT lfm_fold(a.lastfm_user) COLLATE NOCASE
                 GROUP BY a.id, r.profile COLLATE NOCASE
                 ORDER BY total DESC, a.name, r.profile COLLATE NOCASE, a.id LIMIT ?4 OFFSET ?5",
            )?;
            let rows = stmt.query_map(
                params![oldest(now), day_of(now), json, limit, offset],
                |row| {
                    Ok(ProfileRequests {
                        requester: row.get(0)?,
                        profile: row.get(1)?,
                        requests: row.get(2)?,
                    })
                },
            )?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
        .await
    }

    /// Removes daily counts outside the reporting window.
    pub async fn purge_request_totals(&self, now: i64) -> Result<()> {
        self.write_auxiliary(move |tx| {
            tx.execute("DELETE FROM api_traffic WHERE day < ?1", [oldest(now)])?;
            tx.execute("DELETE FROM profile_requests WHERE day < ?1", [oldest(now)])?;
            Ok(())
        })
        .await
    }

    /// Bytes occupied by SQLite pages, excluding pages available for reuse.
    pub async fn database_bytes(&self) -> Result<u64> {
        let main = self.read(crate::compact::used_bytes).await?;
        let cache = self
            .cache_job(JobKind::Read, |conn| {
                if conn.path().is_some_and(|path| !path.is_empty()) {
                    crate::compact::used_bytes(conn)
                } else {
                    Ok(0)
                }
            })
            .await?;
        Ok(main.saturating_add(cache))
    }
}

pub(crate) fn save(tx: &Transaction<'_>, batch: &RequestBatch) -> Result<()> {
    let mut traffic = tx.prepare_cached(
        "INSERT INTO api_traffic(day, account_id, requests, ingress, egress)
         SELECT ?1, id, ?3, ?4, ?5 FROM accounts WHERE id = ?2
         ON CONFLICT DO UPDATE SET requests = requests + excluded.requests,
         ingress = ingress + excluded.ingress, egress = egress + excluded.egress",
    )?;
    for ((day, account), t) in &batch.traffic {
        traffic.execute(params![day, account, t.requests, t.ingress, t.egress])?;
    }
    let mut insert = tx.prepare_cached(
        "INSERT INTO profile_requests(day, account_id, profile, requests)
         SELECT ?1, id, ?3, ?4 FROM accounts
         WHERE id = ?2 AND ?3 IS NOT lfm_fold(lastfm_user) COLLATE NOCASE
         ON CONFLICT DO UPDATE SET requests = requests + excluded.requests",
    )?;
    for ((day, account, profile), count) in &batch.profiles {
        insert.execute(params![day, account, profile, count])?;
    }
    Ok(())
}
