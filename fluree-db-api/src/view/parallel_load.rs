//! Loading a dataset's ledgers concurrently, behind the
//! `dataset_parallel_load` read switch.
//!
//! With the switch on, the distinct (ledger, time) pairs a dataset names are
//! loaded up front, at most `cap` at once, into the [`LedgerLoads`] the
//! per-source path reads. That path itself is unchanged: it still runs in the
//! sources' order, selecting each graph, attaching its config and applying
//! its policy, so it builds the dataset, and meets the first error, that it
//! builds and meets with the switch off.

use std::collections::HashSet;
use std::future::Future;
use std::sync::Arc;

use crate::view::fluree_ext::LedgerLoads;
use crate::{DatasetSpec, Fluree, LedgerId, TimeSpec};

/// Run `f` on every item, at most `cap` at once, and return the outputs in
/// the items' order.
///
/// Each item runs on a spawned task, started once one of the `cap` permits
/// frees, so no more than `cap` items run at once. The tasks run inside the
/// caller's span. A panic in an item panics the caller, as it would have
/// inline, and dropping the returned future aborts the items still running.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) async fn run_bounded<T, F, Fut>(items: Vec<T>, cap: usize, f: F) -> Vec<Fut::Output>
where
    T: Send + 'static,
    F: Fn(T) -> Fut,
    Fut: Future + Send + 'static,
    Fut::Output: Send + 'static,
{
    use tracing::Instrument;

    let count = items.len();
    let permits = Arc::new(tokio::sync::Semaphore::new(cap.max(1)));
    let span = tracing::Span::current();
    let mut tasks = tokio::task::JoinSet::new();
    for (index, item) in items.into_iter().enumerate() {
        let permit = Arc::clone(&permits)
            .acquire_owned()
            .await
            .expect("the semaphore is never closed");
        let fut = f(item);
        tasks.spawn(
            async move {
                let output = fut.await;
                drop(permit);
                (index, output)
            }
            .instrument(span.clone()),
        );
    }
    let mut outputs: Vec<Option<Fut::Output>> =
        std::iter::repeat_with(|| None).take(count).collect();
    while let Some(joined) = tasks.join_next().await {
        match joined {
            Ok((index, output)) => outputs[index] = Some(output),
            Err(e) if e.is_panic() => std::panic::resume_unwind(e.into_panic()),
            Err(e) => panic!("a bounded task was cancelled: {e}"),
        }
    }
    outputs
        .into_iter()
        .map(|output| output.expect("every task returns its output"))
        .collect()
}

/// wasm32 twin of [`run_bounded`]: there is no runtime to spawn on, so the
/// items run one after another, in order.
#[cfg(target_arch = "wasm32")]
pub(crate) async fn run_bounded<T, F, Fut>(items: Vec<T>, _cap: usize, f: F) -> Vec<Fut::Output>
where
    F: Fn(T) -> Fut,
    Fut: Future,
{
    let mut outputs = Vec::with_capacity(items.len());
    for item in items {
        outputs.push(f(item).await);
    }
    outputs
}

impl Fluree {
    /// Load every (ledger, time) that `spec`'s members name by address, at
    /// most `cap` at once, for the per-source path to read.
    ///
    /// Each distinct pair loads once, in first-seen order over the default
    /// members and then the named ones, and only the loads that succeed are
    /// kept. A load that fails is left to the per-source path, which loads
    /// that member again in the sources' order: a name that is not a ledger
    /// then resolves as a graph source or is reported missing, and any other
    /// failure surfaces after those of the members before it, as it does with
    /// the switch off.
    pub(crate) async fn preload_dataset_ledgers(
        &self,
        spec: &DatasetSpec,
        cap: usize,
    ) -> LedgerLoads {
        let mut seen = HashSet::new();
        let pairs: Vec<(LedgerId, Option<TimeSpec>)> = spec
            .sources()
            .filter_map(|source| {
                Some((source.address()?.id().clone(), source.time_spec().cloned()))
            })
            .filter(|pair| seen.insert(pair.clone()))
            .collect();
        let fluree = Arc::new(self.clone());
        let views = run_bounded(pairs.clone(), cap, |(ledger_id, at)| {
            let fluree = Arc::clone(&fluree);
            async move {
                // Boxed, as `load_dataset_source` boxes its load: the load
                // chain's future is deep, and inline it would be moved on the
                // stack when the task is spawned.
                match at {
                    None => Box::pin(fluree.load_graph_db(&ledger_id)).await,
                    Some(at) => Box::pin(fluree.load_graph_db_at(&ledger_id, at)).await,
                }
            }
        })
        .await;
        let mut loads = LedgerLoads::default();
        for ((ledger_id, at), view) in pairs.into_iter().zip(views) {
            if let Ok(view) = view {
                loads.insert_loaded(ledger_id, at, view);
            }
        }
        loads
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::run_bounded;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn run_bounded_keeps_order() {
        // Earlier items sleep longer (20 ms down to 1 ms), so they finish last.
        let items: Vec<u64> = (0..20).collect();
        let out = run_bounded(items, 20, |i| async move {
            tokio::time::sleep(Duration::from_millis(20 - i)).await;
            i
        })
        .await;
        assert_eq!(out, (0..20).collect::<Vec<u64>>());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn run_bounded_respects_cap() {
        let in_flight = Arc::new(AtomicUsize::new(0));
        let max_seen = Arc::new(AtomicUsize::new(0));
        let items: Vec<usize> = (0..30).collect();
        let out = run_bounded(items, 3, |i| {
            let in_flight = Arc::clone(&in_flight);
            let max_seen = Arc::clone(&max_seen);
            async move {
                let now = in_flight.fetch_add(1, Ordering::SeqCst) + 1;
                max_seen.fetch_max(now, Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(5)).await;
                in_flight.fetch_sub(1, Ordering::SeqCst);
                i
            }
        })
        .await;
        assert_eq!(out, (0..30).collect::<Vec<usize>>());
        let max = max_seen.load(Ordering::SeqCst);
        assert!(max <= 3, "{max} items ran at once under a cap of 3");
        assert!(
            max >= 2,
            "the items never overlapped (at most {max} at once)"
        );
    }
}
