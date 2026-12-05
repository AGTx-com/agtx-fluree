# 21. Extra SHACL data graphs by name prefix

**Status: planned, 4 December 2026; not designed in detail, built or measured.** Turned on by ledger configuration: a ledger that does not use the new selector behaves as stock. Generic: it names no application, vocabulary or deployment.

**What it fixes.** SHACL can read other graphs while it checks a write (`f:additionalDataSource`), but each entry names exactly one graph. A ledger that keeps one graph per record (for example one graph of agreed terms per contract) must add a config entry for every new record's graph, and an entry naming a graph that does not exist yet fails every write. The feature lets one entry name every graph whose IRI starts with a prefix, resolved afresh on each write.

## What happens today

- `f:additionalDataSource` takes `f:GraphRef` values whose `f:graphSource` has one `f:graphSelector`: `f:defaultGraph`, or one graph IRI (`GraphSourceRef.graph_selector`, `fluree-db-core/src/ledger_config.rs`).
- `resolve_additional_data_g_ids` (`fluree-db-api/src/tx.rs`) maps each entry to one graph id: the default graph, a graph the ledger already has, or a graph the same write creates. Any other name fails the write ("a mistyped graph would otherwise hide data a shape should see", [SHACL validation](../docs/guides/cookbook-shacl.md#validating-against-other-graphs)). The validate API resolves the same list (`fluree-db-api/src/validate.rs`).
- So with one graph per record, every new record needs a config write before (or in) the transaction that creates its graph, and the list grows with every record. Per-graph lists (`f:graphOverrides`) have the same limit.

## The change, to be designed

- **A prefix selector.** A graph source may carry `f:graphSelectorPrefix "<prefix>"` instead of `f:graphSelector`. The term name is a working name. It is a string, and an entry may carry one or the other, never both.
- **Resolved on every write,** in the same resolver, to:
  - every graph the ledger has registered at that `t` whose IRI starts with the prefix;
  - plus every graph the write itself creates whose IRI starts with it.
  
  Matching no graph is not an error: the entry then adds nothing.
- **System graphs never match:** the config and txn-meta graphs are excluded, as they are for single-graph entries today.
- **Everything else unchanged:**
  - The graphs found are read with the written graph as one graph, exactly like listed graphs today.
  - Which records are checked is still decided from the graph being written.
  - Only this ledger's graphs: cross-ledger and temporal dimensions stay refused.
  - Per-graph override lists accept the prefix form too.
- **Same answer through the validate API,** which uses the same resolver.

## Cost

Every matching graph is read on every validated write. Choose prefixes that match a bounded set of graphs (for example, the records of one ledger whose writes are scoped to a few counterparts). The resolver scans the graph registry once per write; that is cheap next to validation itself.

## Tests

- **Existing graphs:** two graphs under the prefix and one outside it; a shape that needs a fact from each prefixed graph passes, and the outside graph's facts are not seen.
- **Created graph:** a write that creates a new graph under the prefix and writes a record needing it passes in one transaction.
- **No match:** a prefix that matches nothing adds nothing and fails nothing.
- **System graphs:** a prefix that would match the config or txn-meta graph's IRI never reads them.
- **Single-graph entries are unchanged:** an unknown single graph still fails the write.
- **Validate API:** the same data and config give the same report through validate as through transact.
- **Stock equivalence:** a ledger without the new term gives identical results with and without the change.
