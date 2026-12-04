# 19. Write-side policy reuse

**Status: planned, 3 December 2026; not designed or built.** Behind a startup switch, off by default. The measurement spike used `FLUREE_POLICY_MEMO_WRITES`; the feature's switch name is settled with its design. Generic: it names no application, vocabulary or deployment.

**What it fixes.** Within one write, a policy condition runs again for every staged fact, even when it reads exactly the same inputs from the same state for each of them. This is the write side of [bug 14](../known-issues/14-policy-condition-rerun-per-fact.md) on `main`; [feature 17](17-request-constant-policy-conditions.md) is its read side.

## What goes wrong today

A write that grants a role to many members stages several facts per member: the edge, its annotation and the annotation's fields. Each staged fact re-runs every applicable `f:query` condition. A condition such as "the writer administers this team" has the same answer for every one of them.

- **Bug 14's spike** (`policy-reuse/memo-spike`, 26 November 2026), on an application's write policies before that application narrowed them:

  | Write | Per fact, as stock | With write reuse |
  |---|---|---|
  | grant to 10 members | 5,609 ms | 869 ms |
  | grant to 100 members | timed out at 30 s | 6,954 ms |

  Decisions and post-state memberships were identical.
- **The same kind of write on narrowed policies** (3 December 2026), on a qualified build without write reuse: a role grant to 100 members of a 1,000-member team took 16.9 s, about 170 ms per member. A write with a policy context stages inside the ledger's commit lock (S2), so other writes to that ledger wait for all of it.

## Cause in the source

- **The loop:** `enforce_modify_policy_per_flake` (`fluree-db-transact/src/stage.rs`) checks each staged flake in turn, calling `allow_modify_flake_write_async_detailed` (`fluree-db-policy/src/evaluate.rs`).
- **No condition result is kept:** stock reuses executors per graph and class lookups, never a condition's answer (bug 14, "Cause").

## The change, to be designed

- **Keep a condition's answer for the rest of the write,** keyed by the condition and every input it reads: the fact variables it references (`$this`, `$predicate`, the judged value), the identity, transaction-metadata bindings (feature 4) and the state it is planned against (pre or post).
- **Never reuse** across writes, or for a condition that calls an impure function or has an external pattern (the same classification as feature 17).
- **Decisions and refusal messages are identical** with the switch on or off, including which fact's refusal is returned.

## Tests

- **Equivalence:** every packaged-policy decision suite gives identical decisions and messages with the switch off and on.
- **Count:** with the switch on, a K-fact write by one writer runs a writer-only condition once; with it off, K times.
- **Isolation:** a condition that reads `$this` is not shared between subjects; nothing carries over between two writes.

## Before building

Read bug 14 and the spike first. Other scratch branches (`policy-reuse/step2-wip`, `scratch/step3-spike-split`) hold later write-side work; check them before starting over. Measure on the target application's current policies, with feature 10's counters showing evaluations per condition.
