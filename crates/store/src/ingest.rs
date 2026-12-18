//! Writing scrobbles.

use std::collections::HashMap;

use rusqlite::{Connection, params};

use crate::delta::Delta;
use crate::dims::{Ids, Resolver};
use crate::error::{Result, StoreError};
use crate::library::LibMap;
use crate::pool::Store;
use crate::types::{Scrobble, TimeRange, UserId};
use crate::users::{bump_version, period_day};

impl Store {
    /// Replaces the user's scrobbles in `range` with `scrobbles`, in one transaction.
    ///
    /// Scrobbles in the same second are numbered in the order given, so real duplicates survive
    /// and running the same replace twice leaves the same state. Bumps the user's version when
    /// the window's contents change.
    pub async fn replace_window(
        &self,
        user: UserId,
        range: TimeRange,
        scrobbles: Vec<Scrobble>,
    ) -> Result<()> {
        self.write_user(user, move |tx| replace_window(tx, user, range, &scrobbles))
            .await
    }

    /// Adds scrobbles without removing any, for live sync and locally sent scrobbles.
    pub async fn append_scrobbles(&self, user: UserId, scrobbles: Vec<Scrobble>) -> Result<()> {
        self.write_user(user, move |tx| append(tx, user, &scrobbles))
            .await
    }
}

type WindowRows = HashMap<(i64, i64), Ids>;

fn replace_window(
    conn: &Connection,
    user: UserId,
    range: TimeRange,
    scrobbles: &[Scrobble],
) -> Result<()> {
    let outside = scrobbles
        .iter()
        .find(|s| s.uts < range.from || s.uts >= range.to);
    if let Some(scrobble) = outside {
        return Err(StoreError::OutsideWindow {
            uts: scrobble.uts,
            from: range.from,
            to: range.to,
        });
    }
    let old = window_rows(conn, user, range)?;
    write_plays(conn, user, scrobbles, Some(old))
}

pub(crate) fn append(conn: &Connection, user: UserId, scrobbles: &[Scrobble]) -> Result<()> {
    write_plays(conn, user, scrobbles, None)
}

fn write_plays(
    conn: &Connection,
    user: UserId,
    scrobbles: &[Scrobble],
    mut old: Option<WindowRows>,
) -> Result<()> {
    let mut resolver = Resolver::new(conn);
    let mut map = LibMap::assigning(user);
    let mut delta = Delta::new(period_day(conn, user)?);
    let mut sequences = HashMap::new();
    let mut changed = false;
    let mut insert = conn.prepare_cached(
        "INSERT INTO scrobbles (user_id, uts, seq, track_id, album_id, artist_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(user_id, uts, seq) DO UPDATE SET track_id = excluded.track_id,
         album_id = excluded.album_id, artist_id = excluded.artist_id",
    )?;
    for s in scrobbles {
        let ids = resolver.ids(&s.artist, s.album.as_ref(), &s.track, s.image.as_deref())?;
        let seq = if old.is_some() {
            let next = sequences.entry(s.uts).or_insert(0_i64);
            *next += 1;
            *next - 1
        } else {
            let sql = "SELECT coalesce(max(seq) + 1, 0) FROM scrobbles WHERE user_id=?1 AND uts=?2";
            conn.prepare_cached(sql)?
                .query_row(params![user, s.uts], |row| row.get(0))?
        };
        if let Some(previous) = old.as_mut().and_then(|rows| rows.remove(&(s.uts, seq))) {
            if previous == ids {
                continue;
            }
            delta.add(s.uts, map.ids(conn, previous)?, -1);
        }
        insert.execute(params![user, s.uts, seq, ids.track, ids.album, ids.artist])?;
        delta.add(s.uts, map.ids(conn, ids)?, 1);
        changed = true;
    }
    for ((uts, seq), ids) in old.into_iter().flatten() {
        let sql = "DELETE FROM scrobbles WHERE user_id=?1 AND uts=?2 AND seq=?3";
        conn.prepare_cached(sql)?.execute(params![user, uts, seq])?;
        delta.add(uts, map.ids(conn, ids)?, -1);
        changed = true;
    }
    delta.apply(conn, user)?;
    if changed {
        bump_version(conn, user)?;
    }
    Ok(())
}

fn window_rows(conn: &Connection, user: UserId, range: TimeRange) -> Result<WindowRows> {
    let sql = "SELECT uts, seq, track_id, album_id, artist_id FROM scrobbles \
               WHERE user_id = ?1 AND uts >= ?2 AND uts < ?3";
    let mut stmt = conn.prepare_cached(sql)?;
    let rows = stmt.query_map(params![user, range.from, range.to], |row| {
        Ok((
            (row.get(0)?, row.get(1)?),
            Ids {
                track: row.get(2)?,
                album: row.get(3)?,
                artist: row.get(4)?,
            },
        ))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}
