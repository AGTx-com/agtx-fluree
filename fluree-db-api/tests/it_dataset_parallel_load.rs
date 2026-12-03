//! Parallel dataset loading (the `dataset_parallel_load` read switch).
//!
//! Each test runs one query with the switch off, then on, and compares the
//! answers: the rows (and their order), or the error. The switch is a
//! per-thread override, read on the thread that builds the dataset, so these
//! tests stay on the current-thread runtime of a plain `#[tokio::test]`.

use crate::support::{genesis_ledger, MemoryFluree};
use fluree_db_api::FlureeBuilder;
use fluree_db_core::read_switches::set_thread_read_switches;
use fluree_db_core::ReadSwitches;
use serde_json::{json, Value};

const LEDGERS: usize = 12;
const PREFIX: &str = "PREFIX ex: <http://example.org/>\nPREFIX f: <https://ns.flur.ee/db#>\n";

fn ledger_id(i: usize) -> String {
    format!("test/pl-{i:02}:main")
}

/// Twelve ledgers, each holding three `ex:Item`s with an `ex:n`.
async fn seeded() -> MemoryFluree {
    let fluree = FlureeBuilder::memory().build_memory();
    for i in 0..LEDGERS {
        let items: Vec<Value> = (0..3)
            .map(|k| {
                json!({
                    "@id": format!("ex:item-{i:02}-{k}"),
                    "@type": "ex:Item",
                    "ex:n": i * 10 + k,
                })
            })
            .collect();
        fluree
            .insert(
                genesis_ledger(&fluree, &ledger_id(i)),
                &json!({ "@context": { "ex": "http://example.org/" }, "@graph": items }),
            )
            .await
            .expect("seed ledger");
    }
    fluree
}

/// Clears this thread's switch override when dropped, so a failed assertion
/// cannot carry it into the next test on this thread.
struct ResetSwitches;

impl Drop for ResetSwitches {
    fn drop(&mut self) {
        set_thread_read_switches(None);
    }
}

fn parallel_load(cap: Option<usize>) -> Option<ReadSwitches> {
    Some(ReadSwitches {
        dataset_parallel_load: cap,
        ..Default::default()
    })
}

async fn answer(fluree: &MemoryFluree, sparql: &str) -> Result<Value, String> {
    fluree
        .query_from()
        .sparql(sparql)
        .execute_formatted()
        .await
        .map_err(|e| e.to_string())
}

/// The answer to `sparql` with the switch off, then on with a cap of 4.
async fn off_then_on(
    fluree: &MemoryFluree,
    sparql: &str,
) -> (Result<Value, String>, Result<Value, String>) {
    let _reset = ResetSwitches;
    set_thread_read_switches(parallel_load(None));
    let off = answer(fluree, sparql).await;
    set_thread_read_switches(parallel_load(Some(4)));
    let on = answer(fluree, sparql).await;
    (off, on)
}

fn froms(keyword: &str) -> String {
    (0..LEDGERS)
        .map(|i| format!("{keyword} <{}>\n", ledger_id(i)))
        .collect()
}

/// The SPARQL JSON bindings of an answer.
fn bindings(answer: &Value) -> &Vec<Value> {
    answer["results"]["bindings"]
        .as_array()
        .unwrap_or_else(|| panic!("no bindings in {answer:#}"))
}

#[tokio::test]
async fn same_rows_and_order_across_twelve_ledgers() {
    let fluree = seeded().await;
    let sparql = format!(
        "{PREFIX}SELECT ?s ?n\n{}WHERE {{ ?s a ex:Item ; ex:n ?n }}",
        froms("FROM")
    );
    let (off, on) = off_then_on(&fluree, &sparql).await;
    let off = off.expect("switch off");
    assert_eq!(bindings(&off).len(), LEDGERS * 3, "{off:#}");
    assert_eq!(Ok(off), on);
}

#[tokio::test]
async fn named_graphs_same_rows() {
    let fluree = seeded().await;
    let sparql = format!(
        "{PREFIX}SELECT ?g ?s ?n\n{}WHERE {{ GRAPH ?g {{ ?s ex:n ?n }} }}",
        froms("FROM NAMED")
    );
    let (off, on) = off_then_on(&fluree, &sparql).await;
    let (off, on) = (off.expect("switch off"), on.expect("switch on"));
    let sorted = |answer: &Value| {
        let mut rows: Vec<String> = bindings(answer).iter().map(Value::to_string).collect();
        rows.sort();
        rows
    };
    assert_eq!(bindings(&off).len(), LEDGERS * 3, "{off:#}");
    assert_eq!(sorted(&off), sorted(&on));
}

/// Review Focus 1: one ledger named twice, at head and pinned, loads once per
/// (ledger, time) and answers as with the switch off.
#[tokio::test]
async fn same_ledger_twice_loads_once() {
    let fluree = seeded().await;
    let sparql = format!(
        "{PREFIX}SELECT ?s ?n\nFROM <test/pl-00:main>\nFROM <test/pl-00:main@t:1>\n\
         FROM <test/pl-01:main>\nWHERE {{ ?s a ex:Item ; ex:n ?n }}"
    );
    let (off, on) = off_then_on(&fluree, &sparql).await;
    let off = off.expect("switch off");
    assert!(!bindings(&off).is_empty(), "{off:#}");
    assert_eq!(Ok(off), on);
}

/// Review Focus 2: a missing ledger in the middle of the list fails as it
/// does with the switch off.
#[tokio::test]
async fn missing_ledger_mid_list_same_error() {
    let fluree = seeded().await;
    let sparql = format!(
        "{PREFIX}SELECT ?s ?n\nFROM <test/pl-00:main>\nFROM <test/none:main>\n\
         FROM <test/pl-01:main>\nWHERE {{ ?s a ex:Item ; ex:n ?n }}"
    );
    let (off, on) = off_then_on(&fluree, &sparql).await;
    let off = off.expect_err("a missing ledger fails with the switch off");
    let on = on.expect_err("a missing ledger fails with the switch on");
    assert_eq!(off, on);
}

/// Review Focus 2: the first failing source in the list decides the error.
/// The missing ledger comes first; the pin after it, beyond its ledger's
/// head, fails on its own, but later in the list.
#[tokio::test]
async fn first_failing_source_decides_the_error() {
    let fluree = seeded().await;
    let sparql = format!(
        "{PREFIX}SELECT ?s ?n\nFROM <test/none:main>\nFROM <test/pl-00:main@t:99>\n\
         FROM <test/pl-01:main>\nWHERE {{ ?s a ex:Item ; ex:n ?n }}"
    );
    let (off, on) = off_then_on(&fluree, &sparql).await;
    let off = off.expect_err("a missing ledger fails with the switch off");
    let on = on.expect_err("a missing ledger fails with the switch on");
    assert!(off.contains("test/none"), "{off}");
    assert_eq!(off, on);
}

#[tokio::test]
async fn history_range_unchanged() {
    let fluree = seeded().await;
    let sparql = format!(
        "{PREFIX}SELECT ?s ?n ?t ?op\nFROM <test/pl-00:main@t:1>\nTO <test/pl-00:main@t:latest>\n\
         WHERE {{ << ?s ex:n ?n >> f:t ?t ; f:op ?op . }}\nORDER BY ?s ?t ?op"
    );
    let (off, on) = off_then_on(&fluree, &sparql).await;
    let off = off.expect("switch off");
    assert_eq!(bindings(&off).len(), 3, "{off:#}");
    assert_eq!(Ok(off), on);
}
