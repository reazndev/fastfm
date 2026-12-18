//! Keeping totals, histograms, rollups, and user counters equal to the scrobbles table.
//!
//! Combine changes before writing so edits that cancel out touch no aggregate rows.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, params};

use crate::buckets::buckets_of;
use crate::dims::Ids;
use crate::error::{Result, changed};
use crate::range::PlayMap;
use crate::types::{Kind, Period, UserId};

/// Net changes to one user's aggregates.
#[derive(Debug, Default)]
pub(crate) struct Delta {
    /// The user's `period_day`; scrobbles from a period's first day on count towards it.
    period_day: Option<i64>,
    totals: HashMap<(Kind, Period, i64), i64>,
    rollups: HashMap<(Kind, i64, i64, i64), i64>,
    counts: HashMap<(i64, i64), i64>,
    plays: i64,
}

impl Delta {
    /// A delta for a user whose period totals end on `period_day`.
    pub(crate) fn new(period_day: Option<i64>) -> Self {
        Self {
            period_day,
            ..Self::default()
        }
    }

    /// Counts one scrobble in (`sign` 1) or out (`sign` -1). `ids` are the library entities
    /// the scrobble counts under.
    pub(crate) fn add(&mut self, uts: i64, ids: Ids, sign: i64) {
        self.plays += sign;
        for (kind, id) in ids.by_kind() {
            self.add_entity(uts, (kind, id), sign);
        }
        for key in buckets_of(uts) {
            *self.counts.entry(key).or_default() += sign;
        }
    }

    /// Moves one scrobble at `uts` from one entity of `kind` to another, leaving the scrobble
    /// counts alone.
    pub(crate) fn shift(&mut self, uts: i64, kind: Kind, (from, to): (i64, i64)) {
        self.add_entity(uts, (kind, from), -1);
        self.add_entity(uts, (kind, to), 1);
    }

    fn add_entity(&mut self, uts: i64, (kind, id): (Kind, i64), sign: i64) {
        let period_day = self.period_day;
        let periods = Period::ALL
            .into_iter()
            .filter(|period| match (period, period_day) {
                (Period::Overall, _) => true,
                (_, Some(day)) => uts >= period.start(day),
                (_, None) => false,
            });
        for period in periods {
            *self.totals.entry((kind, period, id)).or_default() += sign;
        }
        for (level, bucket) in buckets_of(uts) {
            *self.rollups.entry((kind, level, bucket, id)).or_default() += sign;
        }
    }

    /// Adds `sign` times `plays` (entity id to plays) to the totals of one period.
    pub(crate) fn add_plays(&mut self, kind: Kind, period: Period, plays: &PlayMap, sign: i64) {
        for (id, count) in plays {
            *self.totals.entry((kind, period, *id)).or_default() += sign * count;
        }
    }

    /// Writes the changes and updates the user's counters.
    pub(crate) fn apply(self, conn: &Connection, user: UserId) -> Result<()> {
        let mut ranks = RankChanges::default();
        let mut distinct: HashMap<Kind, i64> = HashMap::new();
        let mut totals: Vec<_> = self.totals.into_iter().collect();
        totals.sort_unstable_by_key(|((kind, period, id), _)| (kind.code(), period.index(), *id));
        for ((kind, period, id), change) in totals {
            if change != 0 {
                let (old, new) = apply_total(conn, user, (kind, period, id), change)?;
                ranks.move_entity(kind, period, (old, new));
                let entities = i64::from(new > 0) - i64::from(old > 0);
                if period == Period::Overall {
                    *distinct.entry(kind).or_default() += entities;
                }
            }
        }
        ranks.apply(conn, user)?;
        apply_rollups(conn, user, self.rollups)?;
        for ((level, bucket), change) in self.counts {
            if change != 0 {
                let key = [("user_id", user.0), ("lvl", level), ("bucket", bucket)];
                add_counter(conn, "user_scrobble_rollup", &key, change)?;
            }
        }
        let sql = "UPDATE users SET playcount = playcount + ?2, artist_count = artist_count + ?3, \
                   album_count = album_count + ?4, track_count = track_count + ?5 WHERE id = ?1";
        let by_kind = |kind| distinct.get(&kind).copied().unwrap_or_default();
        let values = params![
            user,
            self.plays,
            by_kind(Kind::Artist),
            by_kind(Kind::Album),
            by_kind(Kind::Track)
        ];
        changed(conn.prepare_cached(sql)?.execute(values)?)
    }
}

fn apply_rollups(
    conn: &Connection,
    user: UserId,
    changes: HashMap<(Kind, i64, i64, i64), i64>,
) -> Result<()> {
    let mut rows: Vec<_> = changes.into_iter().filter(|(_, n)| *n != 0).collect();
    rows.sort_unstable_by_key(|((kind, lvl, bucket, id), _)| (kind.code(), *lvl, *bucket, *id));
    for group in rows.chunk_by(|a, b| a.0.0 == b.0.0) {
        let Some(((kind, ..), _)) = group.first() else {
            continue;
        };
        if *kind == Kind::Track {
            crate::track_blocks::apply(conn, user, group)?;
            continue;
        }
        let word = kind.word();
        let sql = format!(
            "INSERT INTO user_{word}_rollup(user_id, lvl, bucket, {word}_id, plays)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT DO UPDATE SET plays = plays + excluded.plays"
        );
        let mut upsert = conn.prepare_cached(&sql)?;
        let sql = format!(
            "DELETE FROM user_{word}_rollup WHERE user_id=?1 AND lvl=?2 AND bucket=?3
             AND {word}_id=?4 AND plays <= 0"
        );
        let mut remove = conn.prepare_cached(&sql)?;
        for ((_, level, bucket, id), change) in group {
            upsert.execute(params![user, level, bucket, id, change])?;
            if *change < 0 {
                remove.execute(params![user, level, bucket, id])?;
            }
        }
    }
    Ok(())
}

/// Returns the previous and updated play counts.
fn apply_total(
    conn: &Connection,
    user: UserId,
    (kind, period, id): (Kind, Period, i64),
    change: i64,
) -> Result<(i64, i64)> {
    let word = kind.word();
    let key = "user_id = ?1 AND period = ?2";
    let select = format!("SELECT plays FROM user_{word}_total WHERE {key} AND {word}_id = ?3");
    let values = params![user, period.index(), id];
    let old: i64 = conn
        .prepare_cached(&select)?
        .query_row(values, |row| row.get(0))
        .optional()?
        .unwrap_or(0);
    let new = (old + change).max(0);
    if new == 0 {
        let sql = format!("DELETE FROM user_{word}_total WHERE {key} AND {word}_id = ?3");
        conn.prepare_cached(&sql)?.execute(values)?;
    } else {
        let sql = format!(
            "INSERT INTO user_{word}_total (user_id, period, {word}_id, plays) \
             VALUES (?1, ?2, ?3, ?4) ON CONFLICT DO UPDATE SET plays = excluded.plays"
        );
        conn.prepare_cached(&sql)?
            .execute(params![user, period.index(), id, new])?;
    }
    Ok((old, new))
}

// Thousands of tracks in an import often share the same play count.
#[derive(Default)]
struct RankChanges {
    hist: HashMap<(Kind, Period, i64), i64>,
}

impl RankChanges {
    fn move_entity(&mut self, kind: Kind, period: Period, (old, new): (i64, i64)) {
        for (plays, step) in [(old, -1), (new, 1)] {
            if plays > 0 {
                *self.hist.entry((kind, period, plays)).or_default() += step;
            }
        }
    }

    fn apply(self, conn: &Connection, user: UserId) -> Result<()> {
        for ((kind, period, plays), change) in self.hist {
            let key = [
                ("user_id", user.0),
                ("period", period.index()),
                ("plays", plays),
            ];
            add_counter(conn, &format!("user_{}_hist", kind.word()), &key, change)?;
        }
        Ok(())
    }
}

/// Adds `change` to the counter of the row `key` in `table`, and deletes the row at zero.
/// Counter tables name the counter `n` or `plays`.
fn add_counter(conn: &Connection, table: &str, key: &[(&str, i64)], change: i64) -> Result<()> {
    if change == 0 {
        return Ok(());
    }
    let counter = if table.ends_with("_hist") {
        "n"
    } else {
        "plays"
    };
    let names: Vec<&str> = key.iter().map(|(name, _)| *name).collect();
    let marks: Vec<String> = (1..=key.len() + 1).map(|at| format!("?{at}")).collect();
    let upsert = format!(
        "INSERT INTO {table} ({}, {counter}) VALUES ({}) ON CONFLICT DO UPDATE \
         SET {counter} = {counter} + excluded.{counter}",
        names.join(", "),
        marks.join(", ")
    );
    let values: Vec<i64> = key
        .iter()
        .map(|(_, value)| *value)
        .chain([change])
        .collect();
    if change > 0 {
        conn.prepare_cached(&upsert)?
            .execute(rusqlite::params_from_iter(&values))?;
        return Ok(());
    }
    let upsert = format!("{upsert} RETURNING {counter}");
    let left: i64 = conn
        .prepare_cached(&upsert)?
        .query_row(rusqlite::params_from_iter(&values), |row| row.get(0))?;
    if left <= 0 {
        let matches: Vec<String> = names
            .iter()
            .zip(&marks)
            .map(|(name, mark)| format!("{name} = {mark}"))
            .collect();
        let delete = format!("DELETE FROM {table} WHERE {}", matches.join(" AND "));
        let keys = values.iter().take(key.len());
        conn.prepare_cached(&delete)?
            .execute(rusqlite::params_from_iter(keys))?;
    }
    Ok(())
}
