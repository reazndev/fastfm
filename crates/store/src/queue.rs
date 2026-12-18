//! Bounded admission to SQLite workers. Waiting for a slot yields to the async runtime.

use std::sync::Arc;
use std::thread;
use std::time::Instant;

use crossbeam_channel::{Receiver, Sender};
use rusqlite::Connection;
use tokio::sync::{Semaphore, oneshot};

use crate::{Result, StoreError};

type Job = Box<dyn FnOnce(&mut Connection) + Send>;

// Limit queued work independently of the number of open HTTP connections.
const SLOTS_PER_WORKER: usize = 32;

#[derive(Clone, Debug)]
pub(crate) struct Queue {
    sender: Sender<Job>,
    slots: Arc<Semaphore>,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum JobKind {
    Read,
    Write,
}

impl Queue {
    pub(crate) fn single(name: &str, conn: Connection) -> Result<Self> {
        Self::start(name, std::iter::once(Ok(conn)))
    }

    pub(crate) fn start(
        name: &str,
        connections: impl ExactSizeIterator<Item = Result<Connection>>,
    ) -> Result<Self> {
        let capacity = connections.len().saturating_mul(SLOTS_PER_WORKER).min(4096);
        let (sender, receiver) = crossbeam_channel::bounded(capacity);
        for (index, conn) in connections.enumerate() {
            spawn(format!("{name}-{index}"), conn?, receiver.clone())?;
        }
        Ok(Self {
            sender,
            slots: Arc::new(Semaphore::new(capacity)),
        })
    }

    pub(crate) async fn submit<T, F>(&self, kind: JobKind, f: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> Result<T> + Send + 'static,
    {
        let start = Instant::now();
        let depth = self.sender.len();
        let permit = Arc::clone(&self.slots)
            .acquire_owned()
            .await
            .map_err(|_| StoreError::Closed)?;
        let (reply, answer) = oneshot::channel();
        let job: Job = Box::new(move |conn| {
            drop(permit);
            if kind == JobKind::Read && reply.is_closed() {
                return;
            }
            tracing::trace!(
                wait_us = start.elapsed().as_micros(),
                queued = depth,
                worker = thread::current().name(),
                "starting database job"
            );
            let _ = reply.send(f(conn));
        });
        // Each queued job owns one permit until a worker removes it from the channel.
        self.sender.try_send(job).map_err(|_| StoreError::Closed)?;
        answer.await.map_err(|_| StoreError::Closed)?
    }
}

fn spawn(name: String, mut conn: Connection, jobs: Receiver<Job>) -> Result<()> {
    thread::Builder::new().name(name).spawn(move || {
        while let Ok(job) = jobs.recv() {
            job(&mut conn);
        }
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::task::{Context, Waker};

    use super::*;

    #[test]
    fn a_full_queue_yields_and_cancelled_reads_skip_the_query() {
        let (sender, receiver) = crossbeam_channel::bounded(1);
        let queue = Queue {
            sender,
            slots: Arc::new(Semaphore::new(1)),
        };
        let mut conn = Connection::open_in_memory().unwrap();
        let calls = Arc::new(AtomicUsize::new(0));
        let submit = |kind| {
            let calls = Arc::clone(&calls);
            queue.submit(kind, move |_| Ok(calls.fetch_add(1, Ordering::Relaxed)))
        };
        let cx = &mut Context::from_waker(Waker::noop());
        {
            let mut read = std::pin::pin!(submit(JobKind::Read));
            assert!(read.as_mut().poll(cx).is_pending());
        }
        {
            let mut write = std::pin::pin!(submit(JobKind::Write));
            assert!(write.as_mut().poll(cx).is_pending());
            assert_eq!(receiver.len(), 1);
            receiver.try_recv().unwrap()(&mut conn);
            assert_eq!(calls.load(Ordering::Relaxed), 0);
            assert!(write.as_mut().poll(cx).is_pending());
        }
        receiver.try_recv().unwrap()(&mut conn);
        assert_eq!(calls.load(Ordering::Relaxed), 1);
    }
}
