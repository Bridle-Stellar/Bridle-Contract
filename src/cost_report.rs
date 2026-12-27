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

use crate::storage::CapMode;
use crate::BridleContractClient;

const WASM_PATH: &str = "target/wasm32v1-none/release/bridle_contract.wasm";

fn measure(n_allow: u32, n_agents: u32) {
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

    client.set_cap_mode(&CapMode::RollingWindow);
    client.check_and_record_spend(&last_agent, &last_dest, &token, &10);
    let r = env.cost_estimate().resources();
    let fee = env.cost_estimate().fee();
    println!(
        "| {:>4} | {:>3} | rolling spend | {:>11} | {:>9} | {:>6} | {:>9} |",
        n_allow, n_agents, r.instructions, r.mem_bytes, r.write_bytes, fee.total
    );

    if n_allow >= crate::storage::MAX_ALLOWLIST_ENTRIES {
        return;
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
}

#[test]
#[ignore]
fn cost_report() {
    println!(
        "| allowlist | agents | call | instructions | mem bytes | write bytes | fee (stroops) |"
    );
    println!("|---|---|---|---|---|---|---|");
    for (a, g) in [(1, 1), (10, 5), (25, 5), (50, 10)] {
        measure(a, g);
    }
}
