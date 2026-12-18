//! A user's history, newest first.

use rusqlite::{Connection, Row, params};

use crate::counts::{count_in, locate};
use crate::dims::{entity_at, track_artist_columns};
use crate::error::{Result, StoreError};
use crate::pool::Store;
use crate::types::{Listing, Page, RecentTrack, TimeRange, UserId};

/// The page is cut from the scrobbles table first, so names are joined for its rows only.
///
/// `LIMIT +?4 OFFSET +?5`: with a bare `?N` there, `SQLite` plans with the bound value and marks
/// the statement stale whenever the statement cache clears the bindings, so every request
/// re-parsed and re-planned the whole statement. That cost about a millisecond a request and,
/// through `SQLite`'s global allocator lock, serialised the reader threads under load.
const PAGE_SQL: &str = concat!(
    "SELECT s.uts, t.id, t.name, t.mbid, t.url, NULL, ",
    track_artist_columns!(),
    ", t.duration, \
        al.id, al.name, al.mbid, NULL, al.image, NULL, NULL, NULL, NULL, \
        l.uts IS NOT NULL, s.seq \
    FROM (SELECT uts, seq, track_id, album_id, artist_id FROM scrobbles \
          WHERE user_id = +?1 AND uts >= ?2 AND (uts, seq) < (?3, ?6) \
          ORDER BY uts DESC, seq DESC LIMIT +?4 OFFSET +?5) s \
    JOIN tracks t ON t.id = s.track_id \
    JOIN artists ar ON ar.id = s.artist_id \
    LEFT JOIN albums al ON al.id = s.album_id \
    LEFT JOIN loved l ON l.user_id = +?1 AND l.track_id = s.track_id \
    ORDER BY s.uts DESC, s.seq DESC"
);

/// A position in one version of a user's history, ordered newest first.
#[derive(Clone, Copy, Debug)]
pub struct HistoryCursor {
    user: UserId,
    from: i64,
    before: (i64, i64),
    version: Option<u64>,
}

impl HistoryCursor {
    /// Starts at the exclusive end of the requested range.
    #[must_use]
    pub fn new(user: UserId, range: TimeRange) -> Self {
        Self {
            user,
            from: range.from,
            before: (range.to, 0),
            version: None,
        }
    }
}

impl Store {
    /// Reads the next chunk without holding a SQLite snapshot while the client consumes it.
    /// A changed user version invalidates the stream before it can mix two snapshots.
    pub async fn history_chunk(
        &self,
        mut cursor: HistoryCursor,
        limit: u32,
    ) -> Result<(Vec<RecentTrack>, Option<HistoryCursor>)> {
        self.read(move |conn| {
            let user = cursor.user;
            let version = conn
                .prepare_cached("SELECT version FROM users WHERE id = ?1")?
                .query_row([user], |row| row.get::<_, u64>(0))?;
            if cursor.version.is_some_and(|previous| previous != version) {
                return Err(StoreError::HistoryChanged);
            }
            cursor.version = Some(version);
            let (until, seq) = cursor.before;
            // One extra row tells us whether we can finish without another read.
            let limit = limit.clamp(1, crate::MAX_LIMIT);
            let mut stmt = conn.prepare_cached(PAGE_SQL)?;
            let mut rows = stmt.query(params![user, cursor.from, until, limit + 1, 0, seq])?;
            let mut items = Vec::new();
            for _ in 0..limit {
                let Some(row) = rows.next()? else {
                    return Ok((items, None));
                };
                let item = recent_from_row(row)?;
                cursor.before = (item.uts, row.get(20)?);
                items.push(item);
            }
            Ok((items, rows.next()?.map(|_| cursor)))
        })
        .await
    }

    /// One page of the user's scrobbles in `range`, newest first, with the range's total.
    pub async fn recent_tracks(
        &self,
        user: UserId,
        range: TimeRange,
        page: Page,
    ) -> Result<Listing<RecentTrack>> {
        self.read(move |conn| recent_tracks(conn, user, range, page))
            .await
    }
}

fn recent_tracks(
    conn: &Connection,
    user: UserId,
    range: TimeRange,
    page: Page,
) -> Result<Listing<RecentTrack>> {
    let total = count_in(conn, user, range)?;
    if page.offset() >= total {
        return Ok(Listing {
            items: Vec::new(),
            page,
            total,
        });
    }
    let seek = locate(conn, user, range, page.offset())?;
    let mut stmt = conn.prepare_cached(PAGE_SQL)?;
    let values = params![user, range.from, seek.end, page.limit, seek.skip, 0];
    let items = stmt
        .query_map(values, recent_from_row)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Listing { items, page, total })
}

fn recent_from_row(row: &Row<'_>) -> rusqlite::Result<RecentTrack> {
    let album_id: Option<i64> = row.get(10)?;
    Ok(RecentTrack {
        uts: row.get(0)?,
        track: entity_at(row, 1)?,
        album: album_id.map(|_| entity_at(row, 10)).transpose()?,
        loved: row.get(19)?,
    })
}

#[cfg(test)]
mod tests {
    use rusqlite::{StatementStatus, params};

    use super::PAGE_SQL;

    #[test]
    fn the_page_statement_is_planned_once() {
        let conn = crate::db::open_memory().unwrap();
        for (limit, offset) in [(50, 0), (200, 400), (1000, 7)] {
            let mut stmt = conn.prepare_cached(PAGE_SQL).unwrap();
            let mut rows = stmt
                .query(params![1, 0, 1_i64 << 40, limit, offset, 0])
                .unwrap();
            while rows.next().unwrap().is_some() {}
        }
        let stmt = conn.prepare_cached(PAGE_SQL).unwrap();
        assert_eq!(stmt.get_status(StatementStatus::RePrepare), 0);
    }
}
