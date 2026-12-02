# 17. Request-constant policy conditions

**Status: planned, not started.** Behind the startup switch `FLUREE_POLICY_REQUEST_CONSTANT`, off by default, opted into by read requests as features 11–14 are. It joins this branch with the engine release, because it builds on fact-free reuse (feature 13). Generic: it names no application, vocabulary or deployment.

**What it fixes.** A view policy whose condition reads only who is asking gives the same answer for every fact of a request, yet it runs again for every fact. This is the read side of [bug 14](../known-issues/14-policy-condition-rerun-per-fact.md) on `main`.

## What goes wrong today

A condition such as

```sparql
ASK { $identity <http://www.w3.org/ns/org#memberOf> ?group }
```

reads no variable of the fact being judged. Its answer is fixed for the whole request, but each fact a read returns re-runs it.

Measured on this fork's pinned build (`64f56de8389c`): one read of 600 subjects (four facts each) across 200 ledgers, warm.

| Policy | Warm p50 |
|---|---|
| The reader-only condition above | 108 ms |
| A per-subject condition (`ASK { $this <…/seller> $identity }`) | 97 ms |
| A policy that simply allows | 14 ms |
| The reader-only condition on the policy-reuse spike build, every switch off | 52 ms |
| The same with all eight read switches on, fact-free reuse (feature 13) among them | 43 ms |

## Cause in the source

- **Per-fact evaluation:** `fluree-db-policy/src/evaluate.rs` evaluates view restrictions per flake (`allow_view_flake_async`).
- **The cache was never built:** the query enforcer, `fluree-db-query/src/policy/enforcer.rs`, carries "Caching (TODO): Future versions will cache f:query results to avoid re-executing the same policy query for every flake", and a commented-out `PolicyQueryCache`.

Bug 14 records the write side and the planned-but-undelivered cache.

## The change

- **Classify each condition when the request's policy context is built.** A condition is request-constant when its query:
  - references no fact variable (`?$this`, `?$predicate`, or the judged value);
  - calls no impure function (`NOW()`, `RAND()` and the like, the same list the result cache uses);
  - has no external pattern (`SERVICE`, search, R2RML).
- **Evaluate each request-constant condition once per request and data source,** keep its answer in that request's policy context, and use it for every fact.
- **Other conditions run as today.**
- **The switch** is read once per process; with it off, every condition runs per fact.

## Acceptance tests

- **Same decisions:** identical decisions with the switch off and on, for reader-only, per-subject and mixed condition sets.
- **Impure conditions:** a condition calling `NOW()` or `RAND()` still runs per fact.
- **Errors:** an error in a request-constant condition is returned, never stored as an answer, and the next request runs the condition again.
- **One run:** the policy work counters (feature 10) show one evaluation per request and source for a request-constant condition.
- **Identities:** two requests with different identities each get their own answer.

## Not in scope

Reusing per-subject conditions across the facts of one subject. That is the memo spike's ground, on the `policy-reuse` branches.

## Workaround until then

Grant reader-only access through the identity's own `f:policyClass`, with a policy that simply allows. That works only where configuration lets the identity select its rule groups. It is unavailable when configuration locks the groups, or when a policy source in another ledger makes the identity bind-only.

## History

Planned on 2 December 2026, from the measurements above.
