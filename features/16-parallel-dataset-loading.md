# 16. Parallel dataset loading

**Status: planned, not started.** For this branch, behind the startup switch `FLUREE_DATASET_PARALLEL_LOAD`, off by default. Generic: it names no application, vocabulary or deployment.

**What it fixes.** A query that names many ledgers loads them one after another before it runs. When the ledgers are not in memory, the load times add up.

## What goes wrong today

A SPARQL query with many `FROM` (or `FROM NAMED`) ledgers builds its dataset by loading each source in turn. Each source is loaded and wrapped in its policy before the next starts. Warm ledgers make this cheap; cold ones (after a restart, or after idle eviction) make it slow in proportion to their number.

Measured on this fork's pinned build (`64f56de8389c`, one laptop, file storage):

| Cold ledgers | One query | The same reads as 40 concurrent queries |
|---|---|---|
| 1,000 | 4.4–5.4 s | 0.66–0.70 s |
| 15,000 | 72–86 s | 10.5–11.6 s |

## Cause in the source

`fluree-db-api/src/view/dataset_builder.rs` loads the default graphs in a loop:

```rust
for source in &spec.default_graphs {
    let view = $self.load_dataset_source(source, &mut loads).await?;
    let view = ($apply_policy)(view, source).await?;
    ...
}
```

The named graphs load the same way. Each source is awaited before the next one starts.

## The change

- **Concurrent loading.** With the switch on, load and policy-wrap the sources concurrently, with a cap on how many run at once, then assemble the dataset in the sources' original order.
- **Errors as today.** The error returned is the one the first failing source, in order, returns today.
- **Unchanged paths.** Time-travel and history-range datasets are unchanged.
- **The switch** is read once per process. With it off, today's loop runs.

## Acceptance tests

- **Same answers:** the same rows with the switch off and on, for a query over many ledgers' default graphs, and for one with named graphs.
- **Order:** the dataset's members keep their original order.
- **Errors:** a missing ledger in the middle of the list fails with the same error as today.
- **History:** time-travel and history-range queries return the same results.
- **The cap:** no more loads than the cap run at once.

## Not in scope

- Running the query itself in parallel across ledgers.
- Changing how idle ledgers are evicted.

## Workaround until then

Split the query into several queries over subsets of the ledgers, run them concurrently, and merge the rows. The split can't sort, page or aggregate across the subsets.

## History

Planned on 2 December 2026, from measurements of one query across 200 to 15,000 ledgers.
