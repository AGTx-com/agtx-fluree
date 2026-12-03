//! Process-wide switches for opt-in read features.
//!
//! Every switch is off by default and is read from the environment once per
//! process. With all switches off, readers must take exactly the path they
//! took before the switches existed.

use std::cell::Cell;
use std::sync::OnceLock;

const DATASET_PARALLEL_LOAD: &str = "FLUREE_DATASET_PARALLEL_LOAD";
const POLICY_REQUEST_CONSTANT: &str = "FLUREE_POLICY_REQUEST_CONSTANT";

/// Default concurrency cap when the parallel-load switch is a plain "on".
const DEFAULT_PARALLEL_LOAD_CAP: usize = 16;

/// Opt-in read features. `Default` is every switch off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ReadSwitches {
    /// Concurrency cap for loading the ledgers of a dataset; `None` means off.
    pub dataset_parallel_load: Option<usize>,
    /// Evaluate request-constant policy conditions once per policy context.
    pub policy_request_constant: bool,
}

fn is_on(v: &str) -> bool {
    matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "on")
}

/// Parse the switches from a variable lookup. Pure, so it can be tested
/// without touching the process environment.
///
/// `FLUREE_DATASET_PARALLEL_LOAD`: `1`, `true` or `on` gives a cap of 16, an
/// integer N >= 2 gives a cap of N, anything else (unset, `0`, `false`,
/// unparseable) is off. `FLUREE_POLICY_REQUEST_CONSTANT`: `1`, `true` or `on`.
pub fn parse_read_switches(get: impl Fn(&str) -> Option<String>) -> ReadSwitches {
    let dataset_parallel_load = get(DATASET_PARALLEL_LOAD).and_then(|v| {
        if is_on(&v) {
            return Some(DEFAULT_PARALLEL_LOAD_CAP);
        }
        match v.trim().parse::<usize>() {
            Ok(n) if n >= 2 => Some(n),
            _ => None,
        }
    });
    let policy_request_constant = get(POLICY_REQUEST_CONSTANT).is_some_and(|v| is_on(&v));
    ReadSwitches {
        dataset_parallel_load,
        policy_request_constant,
    }
}

static PROCESS: OnceLock<ReadSwitches> = OnceLock::new();

thread_local! {
    static THREAD_OVERRIDE: Cell<Option<ReadSwitches>> = const { Cell::new(None) };
}

/// The switches in force: the current thread's override if set, otherwise the
/// process value, parsed once from the environment.
pub fn read_switches() -> ReadSwitches {
    if let Some(s) = THREAD_OVERRIDE.with(Cell::get) {
        return s;
    }
    *PROCESS.get_or_init(|| parse_read_switches(|k| std::env::var(k).ok()))
}

/// Test support: set or clear the current thread's override. It does not
/// affect other threads, so tests can compare switch off against on in
/// parallel.
pub fn set_thread_read_switches(switches: Option<ReadSwitches>) {
    THREAD_OVERRIDE.with(|c| c.set(switches));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unset_means_all_off() {
        assert_eq!(parse_read_switches(|_| None), ReadSwitches::default());
    }

    #[test]
    fn parallel_load_values() {
        for (v, want) in [
            ("0", None),
            ("false", None),
            ("1", Some(16)),
            ("true", Some(16)),
            ("on", Some(16)),
            ("4", Some(4)),
            ("junk", None),
        ] {
            let s = parse_read_switches(|k| {
                (k == "FLUREE_DATASET_PARALLEL_LOAD").then(|| v.to_string())
            });
            assert_eq!(s.dataset_parallel_load, want, "{v}");
        }
    }

    #[test]
    fn policy_switch_parses() {
        let s = parse_read_switches(|k| {
            (k == "FLUREE_POLICY_REQUEST_CONSTANT").then(|| "1".to_string())
        });
        assert!(s.policy_request_constant);
    }

    #[test]
    fn thread_override_wins_and_clears() {
        let on = ReadSwitches {
            dataset_parallel_load: Some(2),
            policy_request_constant: true,
        };
        set_thread_read_switches(Some(on));
        assert_eq!(read_switches(), on);
        set_thread_read_switches(None);
        assert_ne!(read_switches(), on);
    }
}
