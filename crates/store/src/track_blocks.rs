//! Sparse track counts for each time bucket. The high bits of a track ID select the row.
//! Each entry stores its low byte and a count. Zero escapes to an eight-byte count.

use rusqlite::{Connection, OptionalExtension, params};

use crate::range::PlayMap;
use crate::{Result, StoreError, UserId};

const WIDTH: i64 = 256;
const PUT: &str = "INSERT INTO track_blocks(user_id, lvl, bucket, block, counts)
                  VALUES (?1, ?2, ?3, ?4, ?5)
                  ON CONFLICT DO UPDATE SET counts = excluded.counts";

fn invalid() -> StoreError {
    StoreError::InvalidValue("invalid track count block".into())
}

fn push(bytes: &mut Vec<u8>, slot: u8, plays: i64) -> Result<()> {
    if plays <= 0 {
        return Err(invalid());
    }
    bytes.push(slot);
    if let Ok(small) = u8::try_from(plays) {
        bytes.push(small);
    } else {
        bytes.push(0);
        bytes.extend_from_slice(&plays.to_be_bytes());
    }
    Ok(())
}

fn decode(mut bytes: &[u8], mut visit: impl FnMut(u8, i64)) -> Result<()> {
    let mut previous = None;
    while !bytes.is_empty() {
        let ([slot, small], rest) = bytes.split_first_chunk::<2>().ok_or_else(invalid)?;
        if previous.is_some_and(|last| last >= *slot) {
            return Err(invalid());
        }
        previous = Some(*slot);
        bytes = rest;
        let plays = if *small == 0 {
            let (wide, rest) = bytes.split_first_chunk::<8>().ok_or_else(invalid)?;
            bytes = rest;
            let value = i64::from_be_bytes(*wide);
            if value < WIDTH {
                return Err(invalid());
            }
            value
        } else {
            i64::from(*small)
        };
        visit(*slot, plays);
    }
    previous.ok_or_else(invalid)?;
    Ok(())
}

/// Converts the old counts in primary key order without sorting a user's whole history.
pub(crate) fn migrate(conn: &Connection) -> Result<()> {
    let mut select = conn.prepare(
        "SELECT user_id, lvl, bucket, track_id, plays FROM user_track_rollup
         ORDER BY user_id, lvl, bucket, track_id",
    )?;
    let mut rows = select.query([])?;
    let mut insert = conn.prepare(PUT)?;
    let mut bytes = Vec::new();
    let mut current = None;
    let mut save = |(user, level, bucket, block): (i64, i64, i64, i64), data: &[u8]| {
        insert.execute(params![user, level, bucket, block, data])
    };
    while let Some(row) = rows.next()? {
        let id: i64 = row.get(3)?;
        let key = (row.get(0)?, row.get(1)?, row.get(2)?, id.div_euclid(WIDTH));
        if let Some(previous) = current
            && previous != key
        {
            save(previous, &bytes)?;
            bytes.clear();
        }
        current = Some(key);
        push(&mut bytes, slot(id)?, row.get(4)?)?;
    }
    if let Some(key) = current {
        save(key, &bytes)?;
    }
    Ok(())
}

fn slot(id: i64) -> Result<u8> {
    u8::try_from(id.rem_euclid(WIDTH)).map_err(|_| invalid())
}

/// Adds a run of whole buckets directly to a chart, without creating per-block maps.
pub(crate) fn sum(
    conn: &Connection,
    user: UserId,
    level: usize,
    buckets: std::ops::Range<i64>,
    plays: &mut PlayMap,
) -> Result<()> {
    let mut stmt = conn.prepare_cached(
        "SELECT block, counts FROM track_blocks
         WHERE user_id = ?1 AND lvl = ?2 AND bucket >= ?3 AND bucket < ?4",
    )?;
    let mut rows = stmt.query(params![user, level, buckets.start, buckets.end])?;
    while let Some(row) = rows.next()? {
        let base = row
            .get::<_, i64>(0)?
            .checked_mul(WIDTH)
            .ok_or_else(invalid)?;
        let bytes = row.get_ref(1)?.as_blob().map_err(|_| invalid())?;
        decode(bytes, |offset, n| {
            *plays.entry(base + i64::from(offset)).or_default() += n;
        })?;
    }
    Ok(())
}

type Change = ((crate::Kind, i64, i64, i64), i64);

/// Applies all changes to each affected block together.
pub(crate) fn apply(conn: &Connection, user: UserId, changes: &[Change]) -> Result<()> {
    let key = |&((_, lvl, bucket, id), _): &Change| (lvl, bucket, id.div_euclid(WIDTH));
    let mut get = conn.prepare_cached(
        "SELECT counts FROM track_blocks WHERE user_id=?1 AND lvl=?2 AND bucket=?3 AND block=?4",
    )?;
    let mut put = conn.prepare_cached(PUT)?;
    let mut delete = conn.prepare_cached(
        "DELETE FROM track_blocks WHERE user_id=?1 AND lvl=?2 AND bucket=?3 AND block=?4",
    )?;
    let mut bytes = Vec::new();
    for group in changes.chunk_by(|a, b| key(a) == key(b)) {
        let (level, bucket, block) = key(group.first().ok_or_else(invalid)?);
        let values = params![user, level, bucket, block];
        let previous: Option<Vec<u8>> = get.query_row(values, |row| row.get(0)).optional()?;
        let mut counts = std::collections::BTreeMap::new();
        if let Some(data) = previous {
            decode(&data, |offset, n| {
                counts.insert(offset, n);
            })?;
        }
        for &((_, _, _, id), change) in group {
            let count = counts.entry(slot(id)?).or_default();
            *count = count.checked_add(change).ok_or_else(invalid)?;
        }
        bytes.clear();
        for (offset, n) in counts {
            if n > 0 {
                push(&mut bytes, offset, n)?;
            }
        }
        if bytes.is_empty() {
            delete.execute(values)?;
        } else {
            put.execute(params![user, level, bucket, block, bytes])?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_and_wide_counts_round_trip() {
        let mut data = Vec::new();
        let cases = [
            (0, 1),
            (1, 127),
            (2, 128),
            (3, 255),
            (4, 256),
            (255, i64::MAX),
        ];
        for (offset, n) in cases {
            push(&mut data, offset, n).unwrap();
        }
        let mut result = Vec::new();
        decode(&data, |offset, n| result.push((offset, n))).unwrap();
        assert_eq!(result, cases);
    }

    #[test]
    fn rejects_empty_truncated_duplicate_and_out_of_order_entries() {
        for bytes in [
            &[][..],
            &[1],
            &[1, 0, 2],
            &[1, 1, 1, 2],
            &[2, 1, 1, 2],
            &[0; 10],
        ] {
            assert!(decode(bytes, |_, _| {}).is_err());
        }
    }
}
