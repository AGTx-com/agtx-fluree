# 20. Parallel write checks

**Status: planned, 3 December 2026; not designed, built or measured.** Behind a startup switch, off by default, with a cap on concurrent checks. Generic: it names no application, vocabulary or deployment.

**What it fixes.** A write's staged facts are checked against policy one after another, so a large write takes the sum of every fact's checks. Each check only reads the ledger's pre- or post-state and depends on no other check.

## What goes wrong today

`enforce_modify_policy_per_flake` (`fluree-db-transact/src/stage.rs`) loops over the staged flakes and awaits `allow_modify_flake_write_async_detailed` for each before starting the next. It stops at the first refusal.

A write with a policy context stages inside the ledger's commit lock (S2), so the whole sequence also holds back every other write to that ledger. A role grant to 100 members of a 1,000-member team took 16.9 s (3 December 2026; see [feature 19](19-write-policy-reuse.md)).

## The change, to be designed

- **Check staged facts concurrently,** up to a configured cap, so wall time falls toward the slowest share rather than the sum. Total work is unchanged.
- **Same decision and message:** the write is refused if any fact is refused, and the refusal returned is the first refusing fact in staging order, exactly as today.
- **Same accounting:** policy tracking and fuel report the same totals as the sequential path.
- **Works with feature 19:** remembered answers are shared safely between concurrent checks, or kept per worker.
- **Bounded:** the cap keeps one large write from taking every core from other requests.

## Order

Do [feature 19](19-write-policy-reuse.md) first: it removes repeated work, and this spreads what is left across cores.

## Tests

- **Equivalence:** every packaged-policy decision suite gives identical decisions and messages with the switch off and on.
- **First refusal:** a write whose facts 3 and 7 are both refused returns fact 3's message under any scheduling.
- **Cap:** no more than the configured number of checks run at once.
