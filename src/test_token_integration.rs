//! Integration tests against a real Stellar Asset Contract token.
//!
//! The existing unit and property tests use mock addresses for the token —
//! they verify that the Bridle contract reads and enforces policy correctly,
//! but they never actually move funds. These tests close the gap identified
//! in AUDIT_READINESS.md by wiring a real SEP-41 Stellar Asset Contract into
//! the test environment and running the full approve-then-transfer flow:
//!
//! 1. The owner funds the agent's wallet by minting tokens.
//! 2. The agent approves Bridle's check then the relayer calls
//!    `token.transfer` — simulating the two-transaction flow the off-chain
//!    relayer performs in production.
//! 3. Balances are asserted before and after to confirm real value moved (or
//!    did not move on a rejection).
//!
//! These tests use `mock_all_auths` for simplicity; the cryptographic
//! signature layer is already exercised by Soroban's own auth-framework
//! tests and the standard token test suite.

use soroban_sdk::{
    symbol_short,
    testutils::{Address as _, Ledger},
    token::StellarAssetClient,
    Address, Env,
};

use crate::policy::SpendOutcome;
use crate::{BridleContract, BridleContractClient};

const DAY: u64 = 86_400;

// -------------------------------------------------------------------------
// Helpers
// -------------------------------------------------------------------------

struct TokenSetup<'a> {
    env: Env,
    client: BridleContractClient<'a>,
    /// The address that holds funds and whose balance is guarded.
    owner: Address,
    agent: Address,
    token_client: StellarAssetClient<'a>,
    token_address: Address,
    destination: Address,
}

/// Builds a full environment:
/// - Registers a Stellar Asset Contract (`register_stellar_asset_contract_v2`)
/// - Deploys and initializes Bridle with that SAC as the governed token
/// - Mints `initial_balance` to the owner address
/// - Adds `destination` to the allowlist
fn token_setup(daily_cap: i128, per_call_max: i128, initial_balance: i128) -> TokenSetup<'static> {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(10 * DAY);

    // Create a Stellar Asset Contract with the owner as the initial admin.
    let owner = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(owner.clone());
    let token_address = sac.address();
    let token_client = StellarAssetClient::new(&env, &token_address);

    // Mint initial balance to the owner so there are real funds to move.
    token_client.mint(&owner, &initial_balance);

    // Deploy Bridle and wire it to the SAC token.
    let agent = Address::generate(&env);
    let destination = Address::generate(&env);

    let contract_id = env.register(BridleContract, ());
    let client = BridleContractClient::new(&env, &contract_id);
    client.initialize(&owner, &agent, &token_address, &daily_cap, &per_call_max);
    client.add_allowlist_entry(&destination, &symbol_short!("compute"));

    TokenSetup {
        env,
        client,
        owner,
        agent,
        token_client,
        token_address,
        destination,
    }
}

// -------------------------------------------------------------------------
// Approved-spend path: Bridle approves → real transfer succeeds, balances move
// -------------------------------------------------------------------------

/// Full happy path: `check_and_record_spend` approves, then the relayer
/// executes `token.transfer`. Asserts that the owner's balance decreased and
/// the destination's balance increased by exactly the spend amount.
#[test]
fn approved_spend_followed_by_transfer_moves_tokens() {
    let s = token_setup(1_000, 300, 10_000);

    let spend_amount = 200_i128;

    // Balances before.
    let owner_before = s.token_client.balance(&s.owner);
    let dest_before = s.token_client.balance(&s.destination);
    assert_eq!(owner_before, 10_000);
    assert_eq!(dest_before, 0);

    // Step 1 — Bridle decision.
    let outcome =
        s.client
            .check_and_record_spend(&s.agent, &s.destination, &s.token_address, &spend_amount);

    let receipt = match outcome {
        SpendOutcome::Approved(r) => r,
        SpendOutcome::Rejected(reason) => panic!("expected Approved, got Rejected({:?})", reason),
    };
    assert_eq!(receipt.spent_today, spend_amount);
    assert_eq!(receipt.remaining_today, 1_000 - spend_amount);

    // Step 2 — Relayer submits the actual transfer (owner → destination).
    // `mock_all_auths` satisfies the `from.require_auth()` inside the SAC.
    s.token_client
        .transfer(&s.owner, &s.destination, &spend_amount);

    // Balances after.
    assert_eq!(
        s.token_client.balance(&s.owner),
        owner_before - spend_amount,
        "owner balance should have decreased by the spend amount"
    );
    assert_eq!(
        s.token_client.balance(&s.destination),
        dest_before + spend_amount,
        "destination balance should have increased by the spend amount"
    );
}

/// Two sequential approved spends accumulate in the daily counter and both
/// result in real token movements.
#[test]
fn two_sequential_approved_spends_accumulate_and_transfer() {
    let s = token_setup(1_000, 300, 10_000);

    for (i, amount) in [200_i128, 300_i128].iter().enumerate() {
        let outcome =
            s.client
                .check_and_record_spend(&s.agent, &s.destination, &s.token_address, amount);
        assert!(
            matches!(outcome, SpendOutcome::Approved(_)),
            "spend {} should be approved",
            i + 1
        );
        s.token_client.transfer(&s.owner, &s.destination, amount);
    }

    assert_eq!(s.token_client.balance(&s.owner), 10_000 - 200 - 300);
    assert_eq!(s.token_client.balance(&s.destination), 200 + 300);
    assert_eq!(s.client.get_spend_status().spent_today, 200 + 300);
}

// -------------------------------------------------------------------------
// Rejected-spend path: balances remain unchanged
// -------------------------------------------------------------------------

/// A spend rejected for exceeding the daily cap leaves both the token balances
/// and the daily counter unchanged.
#[test]
fn rejected_spend_exceeds_daily_cap_leaves_balances_unchanged() {
    // daily_cap = 500, per_call_max = 300, initial balance = 5_000
    let s = token_setup(500, 300, 5_000);

    // Use up 400 of the 500 daily cap.
    let first = s
        .client
        .check_and_record_spend(&s.agent, &s.destination, &s.token_address, &200);
    assert!(matches!(first, SpendOutcome::Approved(_)));
    s.token_client.transfer(&s.owner, &s.destination, &200);

    let second = s
        .client
        .check_and_record_spend(&s.agent, &s.destination, &s.token_address, &200);
    assert!(matches!(second, SpendOutcome::Approved(_)));
    s.token_client.transfer(&s.owner, &s.destination, &200);

    assert_eq!(s.client.get_spend_status().spent_today, 400);

    // Snapshot balances after the two approved transfers.
    let owner_mid = s.token_client.balance(&s.owner);
    let dest_mid = s.token_client.balance(&s.destination);

    // Now try a third spend that would push past the 500 cap.
    let third = s
        .client
        .check_and_record_spend(&s.agent, &s.destination, &s.token_address, &200);
    assert!(
        matches!(third, SpendOutcome::Rejected(_)),
        "spend should be rejected for exceeding daily cap"
    );

    // Relayer must not submit the transfer on a Rejected outcome.
    // Balances are unchanged.
    assert_eq!(
        s.token_client.balance(&s.owner),
        owner_mid,
        "owner balance must not change after a rejection"
    );
    assert_eq!(
        s.token_client.balance(&s.destination),
        dest_mid,
        "destination balance must not change after a rejection"
    );
    // Daily counter is also unchanged.
    assert_eq!(s.client.get_spend_status().spent_today, 400);
}

/// A spend rejected for exceeding the per-call max leaves balances unchanged.
#[test]
fn rejected_spend_exceeds_per_call_max_leaves_balances_unchanged() {
    let s = token_setup(10_000, 100, 5_000);

    let owner_before = s.token_client.balance(&s.owner);
    let dest_before = s.token_client.balance(&s.destination);

    // 101 is one over the per-call max of 100.
    let outcome = s
        .client
        .check_and_record_spend(&s.agent, &s.destination, &s.token_address, &101);
    assert!(
        matches!(outcome, SpendOutcome::Rejected(_)),
        "spend should be rejected for exceeding per-call max"
    );

    assert_eq!(s.token_client.balance(&s.owner), owner_before);
    assert_eq!(s.token_client.balance(&s.destination), dest_before);
    assert_eq!(s.client.get_spend_status().spent_today, 0);
}

/// A spend rejected because the destination is not on the allowlist leaves
/// balances unchanged.
#[test]
fn rejected_spend_unlisted_destination_leaves_balances_unchanged() {
    let s = token_setup(1_000, 300, 5_000);
    let stranger = Address::generate(&s.env);

    let owner_before = s.token_client.balance(&s.owner);

    let outcome = s
        .client
        .check_and_record_spend(&s.agent, &stranger, &s.token_address, &100);
    assert!(
        matches!(outcome, SpendOutcome::Rejected(_)),
        "spend to unlisted destination should be rejected"
    );

    assert_eq!(s.token_client.balance(&s.owner), owner_before);
    assert_eq!(s.token_client.balance(&stranger), 0);
    assert_eq!(s.client.get_spend_status().spent_today, 0);
}

/// A spend rejected because the kill switch is active leaves balances unchanged.
#[test]
fn rejected_spend_kill_switch_active_leaves_balances_unchanged() {
    let s = token_setup(1_000, 300, 5_000);
    s.client.set_kill_switch(&true);

    let owner_before = s.token_client.balance(&s.owner);
    let dest_before = s.token_client.balance(&s.destination);

    let outcome = s
        .client
        .check_and_record_spend(&s.agent, &s.destination, &s.token_address, &100);
    assert!(
        matches!(outcome, SpendOutcome::Rejected(_)),
        "spend should be rejected with kill switch active"
    );

    assert_eq!(s.token_client.balance(&s.owner), owner_before);
    assert_eq!(s.token_client.balance(&s.destination), dest_before);
    assert_eq!(s.client.get_spend_status().spent_today, 0);
}

// -------------------------------------------------------------------------
// Day rollover with real token balances
// -------------------------------------------------------------------------

/// After a day boundary rolls over, a full day's cap is available again.
/// Balances from yesterday's approved transfer are preserved.
#[test]
fn day_rollover_restores_full_cap_with_real_token() {
    let s = token_setup(1_000, 300, 10_000);

    // Spend 300 on day 10.
    let first = s
        .client
        .check_and_record_spend(&s.agent, &s.destination, &s.token_address, &300);
    assert!(matches!(first, SpendOutcome::Approved(_)));
    s.token_client.transfer(&s.owner, &s.destination, &300);
    assert_eq!(s.client.get_spend_status().spent_today, 300);

    // Move to day 11.
    s.env.ledger().set_timestamp(11 * DAY);

    // Counter resets; a fresh 300 is now available.
    assert_eq!(s.client.get_spend_status().spent_today, 0);

    let second = s
        .client
        .check_and_record_spend(&s.agent, &s.destination, &s.token_address, &300);
    assert!(
        matches!(second, SpendOutcome::Approved(_)),
        "second spend on the new day should be approved"
    );
    s.token_client.transfer(&s.owner, &s.destination, &300);

    // Destination accumulated transfers from both days.
    assert_eq!(s.token_client.balance(&s.destination), 300 + 300);
    // Owner lost both transfers.
    assert_eq!(s.token_client.balance(&s.owner), 10_000 - 300 - 300);
}
