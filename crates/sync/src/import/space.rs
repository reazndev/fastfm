//! Pause imports on a low database volume without refetching their in-flight windows.

use std::time::Duration;

use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

use crate::context::Context;
use crate::error::{Result, SyncError};

use lfm_store::DISK_RESERVE_BYTES as RESERVE;

pub(super) async fn wait(ctx: &Context, stop: &CancellationToken) -> Result<()> {
    wait_for_space(
        || ctx.store.database_free_bytes(),
        ctx.config.import_retry,
        stop,
    )
    .await
}

async fn wait_for_space<F: Future<Output = lfm_store::Result<Option<u64>>>>(
    available: impl Fn() -> F,
    retry: Duration,
    stop: &CancellationToken,
) -> Result<()> {
    let mut paused = false;
    loop {
        if stop.is_cancelled() {
            return Err(SyncError::Stopped);
        }
        let Some(bytes) = available().await?.filter(|&bytes| bytes < RESERVE) else {
            if paused {
                info!("resuming import after disk space check");
            }
            return Ok(());
        };
        if !paused {
            warn!(
                free_bytes = bytes,
                reserve_bytes = RESERVE,
                "import paused until more space is available on the database volume"
            );
            paused = true;
        }
        tokio::select! {
            () = stop.cancelled() => return Err(SyncError::Stopped),
            () = tokio::time::sleep(retry) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[tokio::test]
    async fn rechecks_until_the_reserve_recovers() {
        let free = Cell::new(RESERVE - 2);
        let check = || async {
            let bytes = free.get();
            free.set(bytes + 1);
            Ok(Some(bytes))
        };
        wait_for_space(check, Duration::ZERO, &CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(free.get(), RESERVE + 1);
    }

    #[tokio::test]
    async fn no_reading_does_not_block_imports() {
        wait_for_space(
            || async { Ok(None) },
            Duration::ZERO,
            &CancellationToken::new(),
        )
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn shutdown_interrupts_a_paused_import() {
        let stop = CancellationToken::new();
        let check = || async {
            stop.cancel();
            Ok(Some(0))
        };
        let result = wait_for_space(check, Duration::from_secs(60), &stop).await;
        assert!(matches!(result, Err(SyncError::Stopped)));
    }
}
