//! Concurrent misses on one cache entry share a single fetch or render.

use std::collections::HashMap;
use std::future::Future;
use std::hash::Hash;
use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::OnceCell;

/// Calls in flight, by key. The first caller of a key runs the call; callers that arrive while
/// it runs wait for its result. If the first caller is cancelled, a waiter takes over.
#[derive(Debug)]
pub(crate) struct Flights<K, V> {
    calls: Mutex<HashMap<K, Arc<OnceCell<V>>>>,
}

impl<K, V> Default for Flights<K, V> {
    fn default() -> Self {
        Self {
            calls: Mutex::default(),
        }
    }
}

impl<K: Hash + Eq + Clone, V: Clone> Flights<K, V> {
    /// Runs `fetch` for `key`, or waits for the run already in flight.
    pub(crate) async fn run<F, Fut>(&self, key: &K, fetch: F) -> V
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = V>,
    {
        // Drop the local slot before checking for the last caller, even on cancellation.
        let _cleanup = Cleanup { flights: self, key };
        let slot = Arc::clone(self.lock().entry(key.clone()).or_default());
        slot.get_or_init(fetch).await.clone()
    }

    /// Whether a call for `key` is running.
    pub(crate) fn is_running(&self, key: &K) -> bool {
        self.lock().contains_key(key)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<K, Arc<OnceCell<V>>>> {
        self.calls.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

struct Cleanup<'a, K: Hash + Eq + Clone, V: Clone> {
    flights: &'a Flights<K, V>,
    key: &'a K,
}

impl<K: Hash + Eq + Clone, V: Clone> Drop for Cleanup<'_, K, V> {
    fn drop(&mut self) {
        let mut calls = self.flights.lock();
        if calls
            .get(self.key)
            .is_some_and(|slot| slot.initialized() || Arc::strong_count(slot) == 1)
        {
            calls.remove(self.key);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;

    use super::*;

    async fn slow_count(calls: Arc<AtomicU32>) -> u32 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        calls.fetch_add(1, Ordering::SeqCst) + 1
    }

    #[tokio::test]
    async fn concurrent_callers_share_one_call() {
        let flights: Arc<Flights<&str, u32>> = Arc::default();
        let calls = Arc::new(AtomicU32::new(0));
        let tasks: Vec<_> = (0..8)
            .map(|_| {
                let (flights, calls) = (Arc::clone(&flights), Arc::clone(&calls));
                tokio::spawn(async move { flights.run(&"k", || slow_count(calls)).await })
            })
            .collect();
        for task in tasks {
            assert_eq!(task.await.unwrap(), 1);
        }
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert!(!flights.is_running(&"k"));
    }

    #[test]
    fn cancellation_releases_the_last_callers_slot() {
        let flights: Flights<&str, u32> = Flights::default();
        {
            let mut pending = std::pin::pin!(flights.run(&"k", std::future::pending));
            let cx = &mut std::task::Context::from_waker(std::task::Waker::noop());
            assert!(pending.as_mut().poll(cx).is_pending());
            assert!(flights.is_running(&"k"));
        }
        assert!(!flights.is_running(&"k"));
    }

    #[tokio::test]
    async fn a_waiter_takes_over_after_its_leader_is_cancelled() {
        let flights: Flights<&str, u32> = Flights::default();
        let mut waiter = std::pin::pin!(flights.run(&"k", || async { 7 }));
        {
            let mut leader = std::pin::pin!(flights.run(&"k", std::future::pending));
            let cx = &mut std::task::Context::from_waker(std::task::Waker::noop());
            assert!(leader.as_mut().poll(cx).is_pending());
            assert!(waiter.as_mut().poll(cx).is_pending());
        }
        assert!(flights.is_running(&"k"));
        assert_eq!(waiter.await, 7);
        assert!(!flights.is_running(&"k"));
    }
}
