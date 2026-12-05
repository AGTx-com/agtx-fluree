# Features

This fork's features, on the `full-patch` branch, beside the code they describe. Each is generic: it names no application, vocabulary or deployment. Engine bugs, fixed or not, are recorded in [the engine bug records](../known-issues/README.md), which this branch shares with `main`.

**How the branches relate.** `main` is the stock Fluree DB v4.2.9 release plus one commit per bug fix. This branch is `main` plus the features, so every fix comes from `main` once. It was rebuilt that way on 27 November 2026, and is rebased onto `main` whenever `main` moves; the tree before that, which carried its own copies of the fixes for bugs 1, 2 and 8 and lacked those for bugs 9 and 11, is kept as the branch `archive/full-patch-pre-split` (`e2595a9`). Every feature commit is unchanged except two: the schema-source feature also carries the local `f:schemaSource` branch for per-graph policy defaults, which the old branch had inside bug 2's fix, and the history feature's test sits before bug 8's regression test.

**How features are turned on.** New features land behind a startup switch that is off by default, so a build with every switch off behaves as stock. The nine features built before that convention have no switch: each is turned on by ledger configuration, server configuration or a request option, or does nothing unless a policy or query uses it; two (2 and 7) are always on.

## Find by symptom

Start here when the engine is slow, wrong or surprising. Each row says what you would notice and where it is already recorded or planned. The record or table row has the measurements, the cause, the fix and its status, so this index never repeats them. The last table lists stock behaviours that are not bugs, each checked in this tree's source or Fluree's own docs and numbered S1, S2… so other documents can cite them; they are designed around rather than diagnosed again. Bugs marked "Report privately" are named here by their effect only.

### Cost

| What you notice | Recorded as |
|---|---|
| A policy condition runs again for every fact a read or write touches, even when nothing it reads differs | [bug 14](../known-issues/14-policy-condition-rerun-per-fact.md); on reads, feature 13 and [feature 17](17-request-constant-policy-conditions.md); on writes, [feature 19](19-write-policy-reuse.md) |
| A large write's policy checks take the sum of its facts' checks, one after another | [feature 20](20-parallel-write-checks.md) |
| A condition that reads only the requester, never the fact, still runs once per fact | [feature 17](17-request-constant-policy-conditions.md), building on feature 13 |
| A read lowers a policy condition's SPARQL again for every fact | feature 14 |
| On reads, an `\|\|` of `EXISTS` tests runs every operand after one already holds | feature 11 |
| A `UNION` condition runs every branch after one has matched | [bug 9](../known-issues/09-policy-check-drops-row-limit.md) |
| An `EXISTS` in a policy condition builds the set of every key before checking one fact | feature 12 |
| A lookup keyed by a `BIND` scans every candidate record | [bug 11](../known-issues/11-lookup-before-bind.md) |
| A policy condition runs slower than the same ordinary query | feature 7 |
| A false policy condition reads every result batch | [bug 6](../known-issues/06-policy-reads-first-batch-only.md) |
| A cold query over many ledgers takes the sum of their load times | [feature 16](16-parallel-dataset-loading.md); S3 |
| The opt-in result cache bypasses any request whose policy has an `f:query` condition | [feature 18](18-cacheable-policy-queries.md); S10 lists the other bypasses |
| You can't see how much work policy evaluation did | feature 10 |

### Wrong answers, decisions or stored data

| What you notice | Recorded as |
|---|---|
| Just after an index install, a named-graph read, write, policy or shape check acts on another graph's recent facts | [bug 1](../known-issues/01-graph-ids-after-index-install.md) |
| A named graph's own policy defaults have no effect | [bug 2](../known-issues/02-per-graph-policy-ignored.md) |
| A post-state policy condition sees nothing in a named graph the same write creates | [bug 3](../known-issues/03-post-state-misses-new-graphs.md) |
| Once an annotation index exists, policy conditions find no edge annotations in named graphs | [bug 4](../known-issues/04-named-graph-annotation-lookups.md) |
| A true policy condition is judged false when its first result batch is empty | [bug 6](../known-issues/06-policy-reads-first-batch-only.md) |
| An `EXISTS` whose `GRAPH` name comes from a `BIND` inside it never matches | [bug 10](../known-issues/10-exists-bind-graph-name.md) |
| After an `OPTIONAL` that found nothing, a `GRAPH` block's rows lose the variable it bound | [bug 12](../known-issues/12-graph-drops-unbound-variable.md) |
| An unsigned insert is refused when its top-level node's type contains "Credential" or it has a `jws` key | [bug 17](../known-issues/17-credential-word-refuses-data.md) |
| A URL `@context` is never loaded, so standard data such as a W3C Verifiable Credential is stored as wrong facts with no warning | the [documented deviation](../known-issues/README.md#documented-deviations-that-store-wrong-data); [feature 15](15-pinned-json-ld-contexts.md) |

### Validation, history and signing

| What you notice | Recorded as |
|---|---|
| A ledger whose shapes come from another ledger accepts data they forbid, until it has used the shapes' namespaces | [bug 13](../known-issues/13-cross-ledger-shapes-skipped.md) |
| A SHACL check that reads one graph per record needs a config entry for every new graph, and an entry naming a graph that doesn't exist yet fails every write | [feature 21](21-additional-data-graphs-by-prefix.md) |
| Removing an edge annotation, its last property or its type leaves the edge unvalidated | feature 2 |
| Time-pinned reads of a named graph fail with `Not found` after many index builds | [bug 5](../known-issues/05-gc-deletes-live-history-files.md) |
| The same history query answers differently by index state after an unchanged fact is re-sent | [bug 8](../known-issues/08-history-invents-retraction.md) |
| On a single server, a signed write commits without a copy of the signed request | [bug 7](../known-issues/07-signed-envelope-dropped.md) |
| The docs' provenance queries for signed writes return nothing, and nothing over HTTP marks a write as signed | [bug 16](../known-issues/16-signed-write-provenance.md) |
| Credential transactions and ECDSA (ES256) signatures from the docs are refused; only EdDSA JWS is accepted | [bug 15](../known-issues/15-credential-transactions-documented-not-built.md) |

### Missing on stock

| You need | Feature |
|---|---|
| Subclasses from a schema graph in the same ledger, in policy and SHACL class checks | 1 |
| Policies that recognise the requester from facts in another graph | 3 |
| Policies that read values a write declares in its transaction metadata | 4 |
| Policies that see the property of the fact being judged | 5 |
| Policy queries that read the transaction-metadata graph | 6 |
| History ranges over named graphs of the same ledger | 8 |
| A write that fails if the ledger moved on, or if it would change nothing | 9 |

### Stock behaviours that are not bugs

Each is the engine's intended or documented behaviour, so it is designed around.

| # | Behaviour | Where |
|---|---|---|
| S1 | A ledger unused for 30 minutes is unloaded within the next minute, and the next request cold-loads it. The server has no setting for this | `fluree-db-api/src/ledger_manager.rs`, `idle_ttl` |
| S2 | Commits to one ledger run one at a time. A write with a policy context, or a pre-built transaction, also stages inside the lock, policy and SHACL checks included; other writes stage outside it and lock only to commit. New reads of the ledger wait while the lock is held (read from the lock types, not measured) | `fluree-db-api/src/ledger_manager.rs`, `lock_for_write`; `fluree-db-api/src/tx_builder.rs` |
| S3 | A query naming several ledgers loads and policy-wraps them one after another | `fluree-db-api/src/view/dataset_builder.rs`; see feature 16 |
| S4 | A policy condition reads only its own ledger. A `SERVICE` to another ledger or endpoint makes the check error, but `SERVICE SILENT` returns no rows, so a `NOT EXISTS` around it holds | `fluree-db-query/src/policy/executor.rs`; `fluree-db-query/src/service.rs` |
| S5 | A policy condition is always planned against the current state, never as a history query | `fluree-db-query/src/policy/executor.rs` |
| S6 | Rules loaded from another ledger (`f:policySource`) judge every write, anonymous ones included, and every write fails if that ledger is missing | `fluree-db-api/src/policy_view.rs` |
| S7 | A cross-ledger source that pins a time (`f:atT`) is rejected | `fluree-db-api/src/cross_ledger/resolver.rs` |
| S8 | Under a cross-ledger policy source, a request's identity only binds: it resolves in the data ledger and cannot choose rules | `docs/security/cross-ledger-policy.md`, "Identity binding under cross-ledger policy" |
| S9 | A request with no identity, policy class or inline policy is governed by the ledger's configured policy defaults; a ledger without them reads open. Fluree's cross-ledger docs say otherwise; not yet run | `fluree-db-api/src/view/fluree_ext.rs`, `wrap_policy_defaults` |
| S10 | The opt-in result cache also bypasses multi-ledger (`FROM`), cross-ledger-governed, reasoning, pinned-time and graph-source requests | `fluree-db-api/src/query/result_cache.rs`; `fluree-db-api/src/view/types.rs`; `fluree-db-api/src/query/mod.rs` |
| S11 | Any trusted issuer can set the identity a request's policies run as (`fluree.identity`, else `sub`); only tokens that choose policies (`fluree.policy`) are limited to the configured policy authorities | `fluree-db-server/src/extract/data_bearer.rs`; `fluree-db-credential/src/jwt_claims.rs` |
| S12 | Unless data auth is `required`, a request without a token names the identity its policies run as, through the `fluree-identity` header or `opts.identity` | `fluree-db-server/src/extract/data_bearer.rs`; `fluree-db-server/src/routes/policy_auth.rs` |
| S13 | Token expiry, not-before and issued-at are checked with a fixed 60-second allowance | `fluree-db-credential/src/jwt_claims.rs`, `CLOCK_SKEW_SECS` |
| S14 | A new event-stream connection first receives the current record of every ledger it subscribes to, then live events. A slow subscriber silently skips missed events, and there is no resume | `fluree-db-server/src/routes/events.rs` |
| S15 | The CLI ignores policy flags (`--as`, `--policy-class` and the rest) on a query routed through the connection path, such as one naming a ledger other than the target | `fluree-db-cli/src/commands/query.rs`, `run_connection_query` |
| S16 | One-shot CLI commands disable ledger caching, so each one cold-loads | `fluree-db-cli/src/context.rs` |

## Built, on this branch

| # | Feature | What it adds | Turned on by | Commit, by subject |
|---|---|---|---|---|
| 1 | Local `f:schemaSource` for policy and SHACL class checks | A ledger whose reasoning takes its ontology from a local graph gets subclass expansion from it in policy `f:onClass` / `f:onProperty` and in SHACL class targeting; stock takes extra schema there only from another ledger | ledger configuration: reasoning with a local `f:schemaSource` | `api: use a local f:schemaSource for policy and SHACL class checks` |
| 2 | SHACL rechecks an edge when its annotation is detached | Detaching an annotation, or removing its last body property or its `rdf:type`, revalidates the surviving edge; `sh:targetSubjectsOf rdf:reifies` selects annotated edges | always, when SHACL is on; stricter than stock | `shacl: revalidate edge endpoints when an annotation is detached` |
| 3 | `f:identitySource` | Binds `?$identity` from a named graph other than the policy source, so rules in one graph can recognise users recorded in another | ledger configuration | `policy: add f:identitySource to bind ?$identity from another graph` |
| 4 | Transaction-metadata bindings | Values a write declares in its transaction metadata become policy variables named `txn<Name>` | server configuration: `transaction_metadata_bindings` | `transact: bind configured txn-meta values as policy variables` |
| 5 | `?$predicate` | Policy queries can see the property of the fact being judged (`$predicate` in SPARQL) | does nothing unless a policy uses it | `policy: bind ?$predicate to the property of the judged fact` |
| 6 | `#txn-meta` inside policy queries | `GRAPH <ledger#txn-meta>` resolves to the transaction-metadata graph, inside policy queries only | does nothing unless a policy uses it | `policy: let policy queries address the ledger's #txn-meta graph` |
| 7 | Binary store and dictionaries for policy queries | Policy queries scan the binary index as ordinary queries do, for speed; decisions are unchanged | always | `policy: attach the binary store and dictionaries to policy queries` |
| 8 | Named graphs in history ranges | A history range (`FROM <ledger@t:a> TO <ledger@t:b>`) accepts `FROM NAMED <ledger#graph>` graphs of the same ledger | does nothing unless a query names them | `query: allow FROM NAMED graphs of the same ledger in history ranges` |
| 9 | `opts.expectedT` and `opts.requireChange` | A write fails if the ledger's `t` differs from the expected one, or, with `requireChange`, if it would change nothing | request options | `transact: add opts.expectedT and opts.requireChange guards` |

Two planner tests come with them: `query: test that GRAPH ?g filters and binds stay outside GRAPH` and `query: test that EXISTS is not pushed into a GRAPH block`. Commits are named by subject because their hashes change each time this branch is rebased onto `main`; `git log --grep` finds them.

## Built, on the engine-release branches

These join this branch with the engine release. They are on the local `policy-reuse/engine-on-bug11` branch today, which is built on `main`; their commit hashes change when they are added here, so they are named by switch.

| # | Feature | What it adds | Turned on by |
|---|---|---|---|
| 10 | Policy work counters | Policy tracking (`{"meta": {"policy": true}}`, or the `fluree-track-policy` header) reports a `policy_work` block: evaluations, lowerings, plans, `UNION` branches, `EXISTS` runs, semijoin builds and rows | when a request asks for policy tracking |
| 11 | Short-circuit `OR` in policy conditions | A policy condition's `\|\|` of `EXISTS` tests stops at the first operand that holds, on reads; decisions are unchanged | `FLUREE_POLICY_OR_SHORT_CIRCUIT`, off by default |
| 12 | Seeded semijoin | A pattern-level `EXISTS` in a policy condition starts from the one outer row instead of building the set of every key | `FLUREE_POLICY_SEEDED_SEMIJOIN`, off by default |
| 13 | Fact-free reuse | A view-policy branch that reads none of the fact's variables runs once for each set of seed values and is replayed for the rest of the read | `FLUREE_POLICY_FACT_FREE`, off by default |
| 14 | Lower once | A read lowers each policy condition's SPARQL once and reuses it | `FLUREE_POLICY_LOWER_ONCE`, off by default |

The write-side counterparts are measurement spikes on scratch branches, not features yet; [feature 19](19-write-policy-reuse.md) plans the first.

## Planned

| # | Feature | Fixes | Status | Record |
|---|---|---|---|---|
| 15 | Pinned JSON-LD contexts: map a context URL to a pinned local copy (never fetched), and refuse URL contexts that aren't pinned; accepting `@graph` container definitions is an optional later part | A URL `@context` is read as a vocabulary prefix and never loaded, so a W3C Verifiable Credential 2.0 is stored as wrong facts with no warning (a documented deviation, recorded on `main`) | Planned, not started | [15-pinned-json-ld-contexts.md](15-pinned-json-ld-contexts.md) |
| 16 | Parallel dataset loading: a query naming many ledgers loads them concurrently, with a cap, keeping their order | Each `FROM` / `FROM NAMED` source loads one after another, so a cold query across many ledgers takes the sum of their load times | Planned, 2 December 2026 | [16-parallel-dataset-loading.md](16-parallel-dataset-loading.md) |
| 17 | Request-constant policy conditions: a condition that reads no fact variable runs once per request and source | Such a condition re-runs for every fact a request touches (the read side of bug 14 on `main`) | Planned, 2 December 2026 | [17-request-constant-policy-conditions.md](17-request-constant-policy-conditions.md) |
| 18 | Cacheable policy queries: a pure `f:query` restriction no longer makes the result cache bypass the request | Any `f:query` restriction makes the opt-in result cache bypass the request | Deferred, 2 December 2026: a request whose rules come from another ledger bypasses the cache anyway (S10) | [18-cacheable-policy-queries.md](18-cacheable-policy-queries.md) |
| 19 | Write-side policy reuse: within one write, a policy condition with the same inputs runs once | Each staged fact re-runs every condition (the write side of bug 14 on `main`) | Planned, 3 December 2026 | [19-write-policy-reuse.md](19-write-policy-reuse.md) |
| 20 | Parallel write checks: a write's staged facts are checked concurrently, up to a cap, returning the same first refusal | The checks run one after another, inside the commit lock (S2) | Planned, 3 December 2026; after 19 | [20-parallel-write-checks.md](20-parallel-write-checks.md) |
| 21 | Extra SHACL data graphs by name prefix: an `f:additionalDataSource` entry may name every graph whose IRI starts with a prefix, resolved on each write | Each entry names one graph, so one graph per record needs a config entry per record, and an entry for a graph that doesn't exist yet fails every write | Planned, 4 December 2026 | [21-additional-data-graphs-by-prefix.md](21-additional-data-graphs-by-prefix.md) |
