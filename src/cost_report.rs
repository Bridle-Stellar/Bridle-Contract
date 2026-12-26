//! Worst-case resource report for the list bounds.
//!
//! Ignored by default because it needs the release wasm, so it measures
//! what the network actually charges for (VM instantiation and wasm
//! execution included) rather than the native test build. Run with:
//!
//! ```bash
//! cargo build --target wasm32v1-none --release
//! cargo test --release cost_report -- --ignored --nocapture
//! ```
//!
//! The numbers it prints are recorded in `docs/COSTS.md`. The largest
//! row is the worst case allowed by `MAX_ALLOWLIST_ENTRIES` / `MAX_AGENTS`;
//! at that size only the spend is measured, since a further add is refused.

extern crate std;

use std::println;

use soroban_sdk::{symbol_short, testutils::Address as _, Address, Env};

use crate::BridleContractClient;

const WASM_PATH: &str = "target/wasm32v1-none/release/bridle_contract.wasm";

/// The committed baseline the regression gate compares against.
const BASELINE_PATH: &str = "docs/cost-baseline.csv";

/// One measured call: its name, then instructions, memory bytes and write
/// bytes, in the same order as the columns of `docs/cost-baseline.csv`.
type Measured = (&'static str, [u64; 3]);

/// Measure the worst-case spend (and, below the list limits, the worst-case
/// allowlist add) for lists of the given sizes. Prints one table row per
/// call and returns the same numbers.
fn measure(n_allow: u32, n_agents: u32) -> std::vec::Vec<Measured> {
    let mut out = std::vec::Vec::new();
    let wasm = std::fs::read(WASM_PATH).expect("build the release wasm first, see module docs");
    let env = Env::default();
    env.mock_all_auths();
    env.cost_estimate().budget().reset_unlimited();
    let id = env.register(wasm.as_slice(), ());
    let client = BridleContractClient::new(&env, &id);

    let owner = Address::generate(&env);
    let first_agent = Address::generate(&env);
    let token = Address::generate(&env);
    client.initialize(&owner, &first_agent, &token, &1_000_000, &1_000);

    let mut last_agent = first_agent;
    client.set_agent_daily_cap(&last_agent, &500_000);
    for _ in 1..n_agents {
        last_agent = Address::generate(&env);
        client.add_agent(&last_agent);
        client.set_agent_daily_cap(&last_agent, &500_000);
    }
    let mut last_dest = Address::generate(&env);
    for _ in 0..n_allow {
        last_dest = Address::generate(&env);
        client.add_allowlist_entry(&last_dest, &symbol_short!("general"));
    }

    // Worst case for a spend: the agent and the destination are the last
    // entries of their lists, so every membership scan walks the full list.
    client.check_and_record_spend(&last_agent, &last_dest, &token, &10);
    let r = env.cost_estimate().resources();
    let fee = env.cost_estimate().fee();
    println!(
        "| {:>4} | {:>3} | spend | {:>11} | {:>9} | {:>6} | {:>9} |",
        n_allow, n_agents, r.instructions, r.mem_bytes, r.write_bytes, fee.total
    );
    out.push((
        "spend",
        [
            r.instructions as u64,
            r.mem_bytes as u64,
            r.write_bytes as u64,
        ],
    ));

    if n_allow >= crate::storage::MAX_ALLOWLIST_ENTRIES {
        return out;
    }
    // Worst case for an owner write: adding one more entry scans the
    // whole list for duplicates and rewrites the instance.
    client.add_allowlist_entry(&Address::generate(&env), &symbol_short!("general"));
    let r = env.cost_estimate().resources();
    let fee = env.cost_estimate().fee();
    println!(
        "| {:>4} | {:>3} | add   | {:>11} | {:>9} | {:>6} | {:>9} |",
        n_allow, n_agents, r.instructions, r.mem_bytes, r.write_bytes, fee.total
    );
    out.push((
        "add",
        [
            r.instructions as u64,
            r.mem_bytes as u64,
            r.write_bytes as u64,
        ],
    ));
    out
}

/// Regression gate: measure every row of `docs/cost-baseline.csv` against
/// the release wasm and fail if any value is more than the tolerance above
/// its baseline. The tolerance is `COST_TOLERANCE_PERCENT` (default 5).
/// Values *below* the baseline pass; refresh the baseline to lock in an
/// improvement (see `docs/COSTS.md`). Run with:
///
/// ```bash
/// cargo build --target wasm32v1-none --release
/// cargo test --release cost_regression -- --ignored --nocapture
/// ```
#[test]
#[ignore]
fn cost_regression() {
    let tolerance: f64 = std::env::var("COST_TOLERANCE_PERCENT")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(5.0);
    let baseline = std::fs::read_to_string(BASELINE_PATH)
        .expect("docs/cost-baseline.csv is missing, see docs/COSTS.md");

    let mut failures: std::vec::Vec<std::string::String> = std::vec::Vec::new();
    let mut measured: std::collections::BTreeMap<(u32, u32), std::vec::Vec<Measured>> =
        std::collections::BTreeMap::new();
    let names = ["instructions", "mem_bytes", "write_bytes"];

    for line in baseline.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let f: std::vec::Vec<&str> = line.split(',').map(str::trim).collect();
        assert_eq!(f.len(), 6, "bad baseline row: {line}");
        let n_allow: u32 = f[0].parse().expect("allowlist size");
        let n_agents: u32 = f[1].parse().expect("agent count");
        let call = f[2];
        let expected: [u64; 3] = [
            f[3].parse().expect("instructions"),
            f[4].parse().expect("mem_bytes"),
            f[5].parse().expect("write_bytes"),
        ];

        let rows = measured
            .entry((n_allow, n_agents))
            .or_insert_with(|| measure(n_allow, n_agents));
        let actual = rows
            .iter()
            .find(|(name, _)| *name == call)
            .unwrap_or_else(|| panic!("no measurement for {call} at {n_allow}/{n_agents}"))
            .1;

        for ((name, base), now) in names.iter().zip(expected).zip(actual) {
            let limit = base as f64 * (1.0 + tolerance / 100.0);
            if now as f64 > limit {
                failures.push(std::format!(
                    "{call} (allowlist {n_allow}, agents {n_agents}) {name}: baseline {base}, \
                     measured {now} ({:+.1}%), limit {limit:.0} at {tolerance}% tolerance",
                    (now as f64 / base as f64 - 1.0) * 100.0,
                ));
            }
        }
    }

    assert!(
        failures.is_empty(),
        "cost regression against docs/cost-baseline.csv:\n{}\n\nIf the increase is intended, \
         refresh the baseline as described in docs/COSTS.md.",
        failures.join("\n")
    );
}

#[test]
#[ignore]
fn cost_report() {
    println!(
        "| allowlist | agents | call | instructions | mem bytes | write bytes | fee (stroops) |"
    );
    println!("|---|---|---|---|---|---|---|");
    for (a, g) in [(1, 1), (10, 5), (25, 5), (50, 10)] {
        let _ = measure(a, g);
    }
}
