//! The `Store` handle and its worker threads.
//!
//! One thread owns the writer connection. A pool of threads, each owning one read-only connection
//! with its own prepared-statement cache, takes read jobs from a shared queue. Async methods send
//! a closure to a thread and await its answer on a oneshot channel, so the tokio runtime never
//! blocks on SQLite.

use std::collections::HashMap;
use std::num::NonZero;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use rusqlite::{Connection, Transaction, TransactionBehavior};

use crate::UserId;
use crate::db::{self, Tuning};
use crate::error::Result;
use crate::memo::{Invalidation, UserMemo};
use crate::queue::{JobKind, Queue};
use crate::requests::RequestBatch;

/// Handle to the database. Cheap to clone; every clone shares the same threads.
#[derive(Clone, Debug)]
pub struct Store {
    inner: Arc<Inner>,
}

#[derive(Debug)]
struct Inner {
    writer: Queue,
    readers: Queue,
    cache: Queue,
    /// Last-used times of API keys, written in one batch by `flush_key_usage`.
    key_usage: Mutex<HashMap<String, i64>>,
    requests: Mutex<RequestBatch>,
    usage_flush: Mutex<()>,
    /// Users by name, valid until their profile or version changes.
    users: UserMemo,
}

impl Store {
    /// Opens or creates the database file at `path`, with one reader per CPU and the default
    /// [`Tuning`].
    pub fn open(path: &Path) -> Result<Self> {
        Self::open_with(path, default_readers(), Tuning::default())
    }

    /// Opens or creates the database file at `path` with `readers` read connections.
    pub fn open_with_readers(path: &Path, readers: usize) -> Result<Self> {
        Self::open_with(path, readers, Tuning::default())
    }

    /// Opens or creates the database file at `path` with `readers` read connections, each
    /// connection set up by `tuning`.
    pub fn open_with(path: &Path, readers: usize, tuning: Tuning) -> Result<Self> {
        let writer = Queue::single("lfm-store-write", db::open_writer(path, tuning)?)?;
        let connections = (0..readers.max(1)).map(|_| db::open_reader(path, tuning));
        let readers = Queue::start("lfm-store-read", connections)?;
        Self::from_queues(writer, readers, Some(path))
    }

    /// Opens a private in-memory database for tests. Reads share the writer connection.
    pub fn open_in_memory() -> Result<Self> {
        let writer = Queue::single("lfm-store-memory", db::open_memory()?)?;
        Self::from_queues(writer.clone(), writer, None)
    }

    fn from_queues(writer: Queue, readers: Queue, path: Option<&Path>) -> Result<Self> {
        let cache = Queue::single("lfm-store-cache", crate::cache::open(path)?)?;
        let key_usage = Mutex::default();
        Ok(Self {
            inner: Arc::new(Inner {
                writer,
                readers,
                cache,
                key_usage,
                requests: Mutex::default(),
                usage_flush: Mutex::default(),
                users: UserMemo::default(),
            }),
        })
    }

    pub(crate) fn requests(&self) -> &Mutex<RequestBatch> {
        &self.inner.requests
    }

    pub(crate) fn key_usage(&self) -> &Mutex<HashMap<String, i64>> {
        &self.inner.key_usage
    }

    pub(crate) fn user_memo(&self) -> &UserMemo {
        &self.inner.users
    }

    /// Runs `f` on a read connection inside one read transaction, so every query in `f` sees
    /// the same snapshot. One transaction also saves the WAL lock round trips that each
    /// statement would otherwise make on its own.
    pub(crate) async fn read<T, F>(&self, f: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&Connection) -> Result<T> + Send + 'static,
    {
        self.inner
            .readers
            .submit(JobKind::Read, move |conn| {
                let tx = conn.transaction_with_behavior(TransactionBehavior::Deferred)?;
                let value = f(&tx)?;
                tx.commit()?;
                Ok(value)
            })
            .await
    }

    /// Runs on the dedicated upstream cache connection.
    pub(crate) async fn cache_job<T, F>(&self, kind: JobKind, job: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> Result<T> + Send + 'static,
    {
        self.inner.cache.submit(kind, job).await
    }

    /// Pin the read transaction before cloning the pending counters. Once the snapshot is
    /// fixed a flush may commit while the reader groups and sorts the report.
    pub(crate) fn usage_snapshot<T>(
        &self,
        conn: &Connection,
        select: impl FnOnce(&RequestBatch) -> T,
    ) -> Result<T> {
        let _guard = self
            .inner
            .usage_flush
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        conn.query_row("SELECT EXISTS(SELECT 1 FROM accounts)", [], |_| Ok(()))?;
        let batch = self
            .requests()
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        Ok(select(&batch))
    }

    pub(crate) async fn flush_on_writer(&self) -> Result<()> {
        let store = self.clone();
        self.inner
            .writer
            .submit(JobKind::Write, move |conn| {
                let _guard = store
                    .inner
                    .usage_flush
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                store.flush_usage_on_writer(conn)
            })
            .await
    }

    /// Returns a bounded batch of unused pages to the filesystem on the writer thread.
    pub async fn reclaim_pages(&self) -> Result<()> {
        self.inner
            .writer
            .submit(JobKind::Write, |conn| crate::compact::reclaim(conn))
            .await
    }

    /// Writes that can change any profile or create a previously missing one.
    pub(crate) async fn write<T, F>(&self, f: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&Transaction<'_>) -> Result<T> + Send + 'static,
    {
        self.transaction(Invalidation::All, f).await
    }

    /// Updates one existing mirrored user.
    pub(crate) async fn write_user<T, F>(&self, user: UserId, f: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&Transaction<'_>) -> Result<T> + Send + 'static,
    {
        self.transaction(Invalidation::User(user), f).await
    }

    /// Updates records that cannot change a mirrored user.
    pub(crate) async fn write_auxiliary<T, F>(&self, f: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&Transaction<'_>) -> Result<T> + Send + 'static,
    {
        self.transaction(Invalidation::None, f).await
    }

    async fn transaction<T, F>(&self, invalidation: Invalidation, f: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&Transaction<'_>) -> Result<T> + Send + 'static,
    {
        let inner = Arc::clone(&self.inner);
        self.inner
            .writer
            .submit(JobKind::Write, move |conn| {
                let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
                let value = f(&tx)?;
                tx.commit()?;
                inner.users.written(invalidation);
                Ok(value)
            })
            .await
    }
}

/// One reader per CPU.
#[must_use]
pub fn default_readers() -> usize {
    std::thread::available_parallelism().map_or(4, NonZero::get)
}

#[cfg(test)]
mod tests {
    use super::Store;

    #[test]
    fn store_is_shareable() {
        fn shareable<T: Clone + Send + Sync + 'static>() {}
        shareable::<Store>();
    }
}
