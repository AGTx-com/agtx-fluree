//! Loading a dataset's ledgers concurrently, behind the
//! `dataset_parallel_load` read switch.
//!
//! With the switch on, the distinct (ledger, time) pairs a dataset names are
//! loaded up front, at most `cap` at once, into the [`LedgerLoads`] the
//! per-source path reads, failures included. That path itself is unchanged:
//! it still runs in the sources' order, selecting each graph, attaching its
//! config and applying its policy, so it builds the dataset, and meets the
//! first error, that it builds and meets with the switch off.

use std::collections::HashMap;
use std::future::Future;
use std::sync::Arc;

use crate::view::fluree_ext::LedgerLoads;
use crate::{DatasetSpec, Fluree, LedgerId, TimeSpec};

/// Run `f` on every item, at most `cap` at once, and return the outputs in
/// the items' order.
///
/// Each item runs on a spawned task, started once one of the `cap` permits
/// frees, so no more than `cap` items run at once (a `cap` of 0 is 1, and one
/// above the semaphore's limit is that limit). The tasks run inside the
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
    let permits = Arc::new(tokio::sync::Semaphore::new(
        cap.clamp(1, tokio::sync::Semaphore::MAX_PERMITS),
    ));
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
    /// most `cap` ledgers at once, for the per-source path to read.
    ///
    /// Each distinct pair loads once. The ledgers come in first-seen order
    /// over the default members and then the named ones, and one ledger's
    /// times load one after another on one task, in the order the members
    /// name them: the first member naming a ledger makes its first load, as
    /// it does with the switch off. (Two loads of one ledger at once would
    /// make one wait on the other's, and a waiter gets a failure only as its
    /// status and text.) After a ledger's load fails, its later times are
    /// left to the per-source path.
    ///
    /// A failed load is kept with its error ([`LedgerLoads::insert_failed`]),
    /// for the first source naming that pair: a name that is not a ledger
    /// then resolves as a graph source or is reported missing, and any other
    /// failure surfaces where the sources' order reaches it.
    pub(crate) async fn preload_dataset_ledgers(
        &self,
        spec: &DatasetSpec,
        cap: usize,
    ) -> LedgerLoads {
        let mut ledgers: Vec<(LedgerId, Vec<Option<TimeSpec>>)> = Vec::new();
        let mut slots: HashMap<LedgerId, usize> = HashMap::new();
        for source in spec.sources() {
            let Some(address) = source.address() else {
                continue;
            };
            let slot = *slots.entry(address.id().clone()).or_insert_with(|| {
                ledgers.push((address.id().clone(), Vec::new()));
                ledgers.len() - 1
            });
            let at = source.time_spec().cloned();
            let times = &mut ledgers[slot].1;
            if !times.contains(&at) {
                times.push(at);
            }
        }
        let fluree = Arc::new(self.clone());
        let views = run_bounded(ledgers.clone(), cap, |(ledger_id, times)| {
            let fluree = Arc::clone(&fluree);
            async move {
                let mut views = Vec::with_capacity(times.len());
                for at in times {
                    // Boxed, as `load_dataset_source` boxes its load: the load
                    // chain's future is deep, and inline it would be moved on
                    // the stack when the task is spawned.
                    let view = match at {
                        None => Box::pin(fluree.load_graph_db(&ledger_id)).await,
                        Some(at) => Box::pin(fluree.load_graph_db_at(&ledger_id, at)).await,
                    };
                    let failed = view.is_err();
                    views.push(view);
                    if failed {
                        break;
                    }
                }
                views
            }
        })
        .await;
        let mut loads = LedgerLoads::default();
        for ((ledger_id, times), views) in ledgers.into_iter().zip(views) {
            for (at, view) in times.into_iter().zip(views) {
                match view {
                    Ok(view) => loads.insert_loaded(ledger_id.clone(), at, view),
                    Err(error) => loads.insert_failed(ledger_id.clone(), at, error),
                }
            }
        }
        loads
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::run_bounded;
    use crate::{DatasetSpec, FlureeBuilder, GraphSource, LedgerId, TimeSpec};
    use serde_json::json;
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

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn run_bounded_takes_any_cap() {
        // No cap, however large (or zero), fails the semaphore that enforces it.
        for cap in [0, usize::MAX] {
            let out = run_bounded(vec![1, 2, 3], cap, |i| async move { i }).await;
            assert_eq!(out, vec![1, 2, 3], "cap {cap}");
        }
    }

    /// The preload loads each distinct (ledger, time) once, at the time it
    /// names, and holds a failed load's error for the first source naming it.
    #[tokio::test]
    async fn preload_loads_each_distinct_pair_once() {
        let fluree = FlureeBuilder::memory().build_memory();
        let item = |n: i64| {
            json!({
                "@context": { "ex": "http://example.org/" },
                "@id": format!("ex:item-{n}"),
                "ex:n": n,
            })
        };
        // `pl/a` has two commits, so its head (t=2) and t=1 differ.
        let a = fluree.create_ledger("pl/a").await.unwrap();
        let a = fluree.insert(a, &item(1)).await.unwrap().ledger;
        fluree.insert(a, &item(2)).await.unwrap();
        let b = fluree.create_ledger("pl/b").await.unwrap();
        fluree.insert(b, &item(3)).await.unwrap();

        let source = |s: &str| GraphSource::parse(s).unwrap();
        let spec = DatasetSpec::new()
            .with_default(source("pl/a:main"))
            .with_default(source("pl/b:main"))
            .with_default(source("pl/a:main@t:1"))
            .with_default(source("pl/none:main"))
            // `pl/a` is `pl/a:main`: one ledger, already named at its head.
            .with_named(source("pl/a"))
            .with_named(source("pl/b:main"))
            .with_named(source("pl/a:main@t:1"))
            .with_named(source("pl/none:main"));
        let mut loads = fluree.preload_dataset_ledgers(&spec, 4).await;

        let id = |s: &str| LedgerId::parse(s).unwrap();
        assert_eq!(
            loads.loaded_pairs(),
            vec![
                (id("pl/a:main"), None, 2),
                (id("pl/a:main"), Some(TimeSpec::AtT(1)), 1),
                (id("pl/b:main"), None, 1),
            ]
        );
        assert_eq!(loads.failed_pairs(), vec![(id("pl/none:main"), None)]);

        // The first source naming the missing ledger takes its failure; the
        // next one loads it again, as with the switch off.
        let missing = id("pl/none:main");
        let error = fluree
            .load_graph_db_in_dataset(&missing, None, &mut loads)
            .await
            .unwrap_err();
        assert!(error.is_not_found(), "{error}");
        assert!(loads.failed_pairs().is_empty());
        let error = fluree
            .load_graph_db_in_dataset(&missing, None, &mut loads)
            .await
            .unwrap_err();
        assert!(error.is_not_found(), "{error}");
    }
}
