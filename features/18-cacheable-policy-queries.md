# 18. Cacheable policy queries

**Status: deferred on 2 December 2026, not started.** A request whose rules come from another ledger (`f:policySource`) bypasses the result cache for that reason alone (S10 in the README's find-by-symptom index), with or without this feature, so it helps only ledgers that hold their own rules. Caching answers under rules from another ledger would need the rule ledger's commit in the cache key; that is a separate change, not planned. Behind the startup switch `FLUREE_POLICY_CACHEABLE_QUERIES`, off by default. Generic: it names no application, vocabulary or deployment.

**What it fixes.** The opt-in query-result cache never answers a request whose policy has an `f:query` restriction, even when that restriction is pure. So reads under any query-based policy are never cached.

## What goes wrong today

A request opts into the result cache with `"opts": {"cache": true}` or the `Fluree-Cache` header. A cached answer is keyed by the request, the state of the ledger it read, and what decides which data it sees, so it is never staler than running the query again.

Any `f:query` restriction in the request's policy makes the cache bypass the request (`x-fdb-cache` reports a bypass). A policy-checked read across many single-ledger requests therefore re-runs every time, even when nothing changed.

## Cause in the source

- **The policy hash gives up:** `fluree-db-policy/src/evaluate.rs`, `hash_view_policy`, returns `false` when a view restriction has an `f:query` condition, because the condition "runs a query of its own, which can call `NOW()` or `RAND()`".
- **The cache then bypasses:** `fluree-db-api/src/query/result_cache.rs` bypasses any request whose policy can't be hashed.

## The change

- **Pure conditions become hashable.** With the switch on, a restriction whose query calls no impure function and has no external pattern (the same tests as feature 17) hashes by its query text and policy values, so the request's cache key covers it.
- **Impure conditions keep bypassing.**
- **Multi-ledger requests (`FROM` datasets) keep bypassing,** as today.
- **The switch** is read once per process. With it off, the cache behaves as today.

## Acceptance tests

- **Correct hits:** a cached hit returns exactly what a fresh run returns.
- **Commits:** a commit to the ledger changes the key, so the next request runs fresh.
- **Identities:** two identities never share an entry.
- **Impure conditions:** a restriction calling `NOW()` or `RAND()` still bypasses.
- **Multi-ledger requests** still bypass.
- **Switch off:** the cache behaves as today.

## Not in scope

Caching each ledger's part of a multi-ledger query.

## Workaround until then

None. Reads under a query-based policy are not cacheable.

## History

Planned on 2 December 2026.
