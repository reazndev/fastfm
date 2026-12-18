//! The upstream response cache: Last.fm's response bodies, kept until they expire.

mod budget;

use std::path::Path;

use rusqlite::{Connection, OpenFlags, OptionalExtension, params};

use crate::error::{Result, StoreError};
use crate::pool::Store;
use crate::queue::JobKind;

const CACHE_ID: i32 = i32::from_be_bytes(*b"FFMC");
const SCHEMA: &str = include_str!("../../../migrations/cache/0001_init.sql");

/// A broken or unavailable cache must not prevent access to the listening history.
pub(crate) fn open(database: Option<&Path>) -> Result<Connection> {
    let Some(database) = database else {
        return initialize(Connection::open_in_memory()?);
    };
    let mut name = database.as_os_str().to_owned();
    name.push(".cache");
    match open_disk(Path::new(&name)) {
        Ok(cache) => Ok(cache),
        Err(error) => {
            tracing::warn!(%error, "disk cache unavailable, using the API memory cache");
            let empty = initialize(Connection::open_in_memory()?)?;
            empty.pragma_update(None, "query_only", true)?;
            Ok(empty)
        }
    }
}

fn open_disk(path: &Path) -> Result<Connection> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    if let Err(error) = options.open(path)
        && error.kind() != std::io::ErrorKind::AlreadyExists
    {
        return Err(StoreError::InvalidValue(format!("opening cache: {error}")));
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW;
    initialize(Connection::open_with_flags(path, flags)?)
}

fn initialize(mut conn: Connection) -> Result<Connection> {
    conn.pragma_update(None, "trusted_schema", false)?;
    if conn.pragma_query_one::<u64>(None, "page_count")? == 0 {
        crate::compact::initialize(&conn)?;
        let tx = conn.transaction()?;
        tx.execute_batch(SCHEMA)?;
        tx.pragma_update(None, "application_id", CACHE_ID)?;
        tx.pragma_update(None, "user_version", 1)?;
        tx.commit()?;
    } else if conn.pragma_query_one::<i32>(None, "application_id")? != CACHE_ID
        || !matches!(conn.pragma_query_one::<u32>(None, "user_version")?, 1 | 2)
    {
        return Err(StoreError::InvalidValue(
            "unrecognized cache database".into(),
        ));
    }
    if conn.pragma_query_one::<u32>(None, "user_version")? == 1 {
        let tx = conn.transaction()?;
        tx.execute_batch(include_str!("../../../migrations/cache/0002_eviction.sql"))?;
        tx.pragma_update(None, "user_version", 2)?;
        tx.commit()?;
    }
    conn.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get::<_, String>(0))?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    Ok(conn)
}

/// A cached upstream response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CachedResponse {
    /// Response body as received.
    pub body: Vec<u8>,
    /// HTTP status.
    pub status: u16,
    /// The `Content-Type` header as received.
    pub content_type: String,
    /// Last.fm's `access-control-*` headers, one `name: value` per line.
    pub headers: String,
    /// When it was fetched, in unix seconds.
    pub fetched_at: i64,
    /// When it goes stale, in unix seconds.
    pub expires_at: i64,
}

impl CachedResponse {
    /// Whether the entry is still fresh at `now`.
    #[must_use]
    pub fn is_fresh(&self, now: i64) -> bool {
        now < self.expires_at
    }
}

const COMPRESSIBLE: std::ops::RangeInclusive<usize> = 1024..=32 * 1024 * 1024;

async fn pack(mut entry: CachedResponse) -> Result<(CachedResponse, Option<usize>)> {
    let size = entry.body.len();
    if !COMPRESSIBLE.contains(&size) {
        return Ok((entry, None));
    }
    // Keep compression off both the async executor and the single SQLite writer.
    tokio::task::spawn_blocking(move || {
        if let Ok(body) = zstd::bulk::compress(&entry.body, 3)
            && body.len() < size
        {
            entry.body = body;
            return (entry, Some(size));
        }
        (entry, None)
    })
    .await
    .map_err(|_| crate::StoreError::Closed)
}

fn unpack(mut entry: CachedResponse, size: Option<usize>) -> Option<CachedResponse> {
    if let Some(size) = size {
        // Treat damaged cache entries as misses and bound allocation before decoding.
        if !COMPRESSIBLE.contains(&size) {
            return None;
        }
        entry.body = zstd::bulk::decompress(&entry.body, size).ok()?;
        if entry.body.len() != size {
            return None;
        }
    }
    Some(entry)
}

impl Store {
    /// The cached response for `key` in `format`, fresh or stale. Callers serve a stale entry and
    /// refresh it in the background.
    pub async fn cache_get(&self, key: &str, format: &str) -> Result<Option<CachedResponse>> {
        let (key, format) = (key.to_owned(), format.to_owned());
        self.cache_job(JobKind::Read, move |conn| {
            let sql = "SELECT body, status, content_type, headers, fetched_at, \
                       expires_at, original_bytes \
                       FROM upstream_cache \
                       WHERE key = ?1 AND format = ?2";
            let entry = conn
                .prepare_cached(sql)?
                .query_row(params![key, format], |row| {
                    Ok((
                        CachedResponse {
                            body: row.get(0)?,
                            status: row.get(1)?,
                            content_type: row.get(2)?,
                            headers: row.get(3)?,
                            fetched_at: row.get(4)?,
                            expires_at: row.get(5)?,
                        },
                        row.get(6)?,
                    ))
                });
            Ok(entry
                .optional()?
                .and_then(|(entry, size)| unpack(entry, size)))
        })
        .await
    }

    /// Stores or replaces the response for `key` in `format`.
    pub async fn cache_put(&self, key: &str, format: &str, entry: CachedResponse) -> Result<()> {
        let (key, format) = (key.to_owned(), format.to_owned());
        let (entry, original_bytes) = pack(entry).await?;
        self.cache_job(JobKind::Write, move |conn| {
            // The unique index repeats key and format. Reserve space for page splits too.
            let payload = (key.len() + format.len()) * 2
                + entry.body.len()
                + entry.content_type.len()
                + entry.headers.len();
            let needed = u64::try_from(payload)
                .unwrap_or(u64::MAX)
                .saturating_add(64 << 10);
            if conn.pragma_query_one::<bool>(None, "query_only")?
                || !budget::can_write(conn, needed)
            {
                return Ok(());
            }
            let mut tx = conn.transaction()?;
            if !budget::make_room(&tx, budget::BUDGET - needed)? {
                tx.commit()?;
                return Ok(());
            }
            let insert = tx.savepoint()?;
            let sql = "INSERT INTO upstream_cache \
                       (key, format, body, status, content_type, headers, fetched_at, \
                       expires_at, original_bytes) \
                       VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) ON CONFLICT (key, format) \
                       DO UPDATE SET body = excluded.body, status = excluded.status, \
                       content_type = excluded.content_type, headers = excluded.headers, \
                       fetched_at = excluded.fetched_at, expires_at = excluded.expires_at, \
                       original_bytes = excluded.original_bytes";
            let e = &entry;
            insert.prepare_cached(sql)?.execute(params![
                key,
                format,
                e.body,
                e.status,
                e.content_type,
                e.headers,
                e.fetched_at,
                e.expires_at,
                original_bytes
            ])?;
            if crate::compact::used_bytes(&insert)? <= budget::BUDGET {
                insert.commit()?;
            } else {
                insert.finish()?;
            }
            tx.commit()?;
            Ok(())
        })
        .await
    }

    /// Deletes entries that expired before `before`. Returns how many were deleted.
    pub async fn cache_purge(&self, before: i64) -> Result<u64> {
        self.cache_job(JobKind::Write, move |conn| {
            if conn.pragma_query_one::<bool>(None, "query_only")? {
                return Ok(0);
            }
            let tx = conn.transaction()?;
            let sql = "DELETE FROM upstream_cache WHERE expires_at < ?1";
            let deleted = tx.prepare_cached(sql)?.execute([before])?;
            budget::make_room(&tx, budget::BUDGET)?;
            tx.commit()?;
            crate::compact::reclaim(conn)?;
            Ok(u64::try_from(deleted).unwrap_or(u64::MAX))
        })
        .await
    }
}
