//! Behavioral tests. Each test name states one behavior the contract
//! guarantees; taken together they're meant to double as documentation of
//! what "the guardrail" actually does at the boundaries.

use soroban_sdk::{
    symbol_short,
    testutils::{Address as _, Events, Ledger, MockAuth, MockAuthInvoke},
    Address, Env, IntoVal,
};

use crate::policy::{RejectReason, SpendOutcome};
use crate::{BridleContract, BridleContractClient};

const DAY: u64 = 86_400;

#[test]
fn data_key_variants_remain_in_append_only_order() {
    let declaration = include_str!("storage.rs")
        .split("pub enum DataKey {")
        .nth(1)
        .expect("DataKey declaration")
        .split('}')
        .next()
        .expect("DataKey variants");
    let variants: std::vec::Vec<_> = declaration
        .lines()
        .filter_map(|line| line.trim().strip_suffix(','))
        .filter(|name| {
            !name.is_empty()
                && name
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || character == '_')
        })
        .collect();

    assert!(
        variants.starts_with(&[
            "Owner",
            "PendingOwner",
            "Agents",
            "Policy",
            "Allowlist",
            "SpendState",
        ]),
        "existing DataKey variants must keep their names and order"
    );
}

struct Setup<'a> {
    env: Env,
    client: BridleContractClient<'a>,
    owner: Address,
    agent: Address,
    token: Address,
    destination: Address,
}

/// Deploys and initializes a contract with a 1_000 daily cap, a 300
/// per-call max, one approved destination, and the clock at the start of
/// a day — the baseline every other test starts from.
fn setup() -> Setup<'static> {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(10 * DAY);

    let contract_id = env.register(BridleContract, ());
    let client = BridleContractClient::new(&env, &contract_id);

    let owner = Address::generate(&env);
    let agent = Address::generate(&env);
    let token = Address::generate(&env);
    let destination = Address::generate(&env);

    client.initialize(&owner, &agent, &token, &1_000, &300);
    client.add_allowlist_entry(&destination, &symbol_short!("compute"));

    Setup {
        env,
        client,
        owner,
        agent,
        token,
        destination,
    }
}

#[test]
fn approves_spend_within_all_limits() {
    let s = setup();

    let outcome = s
        .client
        .check_and_record_spend(&s.agent, &s.destination, &s.token, &100);

    match outcome {
        SpendOutcome::Approved(receipt) => {
            assert_eq!(receipt.spent_today, 100);
            assert_eq!(receipt.remaining_today, 900);
        }
        SpendOutcome::Rejected(reason) => panic!("expected approval, got {:?}", reason),
    }

    let status = s.client.get_spend_status();
    assert_eq!(status.spent_today, 100);
    assert_eq!(status.remaining_today, 900);
}

#[test]
fn rejects_spend_over_daily_cap() {
    let s = setup();

    // Three calls at the per-call max (300 each) eat 900 of the 1_000
    // daily cap, leaving only 100 — each individually legal on its own.
    for _ in 0..3 {
        let outcome = s
            .client
            .check_and_record_spend(&s.agent, &s.destination, &s.token, &300);
        assert!(matches!(outcome, SpendOutcome::Approved(_)));
    }
    assert_eq!(s.client.get_spend_status().spent_today, 900);

    // A fourth call for 150 is well within the per-call max, but only 100
    // remains today — it must be rejected for the daily cap, not allowed
    // through because it individually looks fine.
    let outcome = s
        .client
        .check_and_record_spend(&s.agent, &s.destination, &s.token, &150);
    assert_eq!(
        outcome,
        SpendOutcome::Rejected(RejectReason::ExceedsDailyCap)
    );
    // The rejected attempt must not have moved the counter.
    assert_eq!(s.client.get_spend_status().spent_today, 900);
}

#[test]
fn approves_spend_exactly_to_the_daily_cap_and_rejects_one_stroop_more() {
    let s = setup();

    // 900 of the 1_000 daily cap, in per-call-legal steps.
    for _ in 0..3 {
        s.client
            .check_and_record_spend(&s.agent, &s.destination, &s.token, &300);
    }

    // Spending exactly the remaining 100 reaches the cap and is approved.
    match s
        .client
        .check_and_record_spend(&s.agent, &s.destination, &s.token, &100)
    {
        SpendOutcome::Approved(receipt) => {
            assert_eq!(receipt.spent_today, 1_000);
            assert_eq!(receipt.remaining_today, 0);
        }
        SpendOutcome::Rejected(reason) => panic!("expected approval, got {:?}", reason),
    }

    // One more stroop is over the cap.
    assert_eq!(
        s.client
            .check_and_record_spend(&s.agent, &s.destination, &s.token, &1),
        SpendOutcome::Rejected(RejectReason::ExceedsDailyCap)
    );

    // The counter sits exactly at the cap.
    let status = s.client.get_spend_status();
    assert_eq!(status.spent_today, 1_000);
    assert_eq!(status.spent_today, status.daily_cap);
    assert_eq!(status.remaining_today, 0);
}

#[test]
fn rejects_spend_over_per_call_max() {
    let s = setup();

    let outcome = s
        .client
        .check_and_record_spend(&s.agent, &s.destination, &s.token, &301);

    assert_eq!(
        outcome,
        SpendOutcome::Rejected(RejectReason::ExceedsPerCallMax)
    );
    assert_eq!(s.client.get_spend_status().spent_today, 0);
}

#[test]
fn approves_spend_exactly_equal_to_per_call_max_and_rejects_one_more() {
    let s = setup();

    // `setup` sets per_call_max to 300. One stroop over is rejected by
    // both the preview and the real call, and records nothing.
    assert_eq!(
        s.client
            .preview_spend(&s.agent, &s.destination, &s.token, &301),
        SpendOutcome::Rejected(RejectReason::ExceedsPerCallMax)
    );
    assert_eq!(
        s.client
            .check_and_record_spend(&s.agent, &s.destination, &s.token, &301),
        SpendOutcome::Rejected(RejectReason::ExceedsPerCallMax)
    );
    assert_eq!(s.client.get_spend_status().spent_today, 0);

    // Exactly the per-call max is allowed.
    assert!(matches!(
        s.client
            .preview_spend(&s.agent, &s.destination, &s.token, &300),
        SpendOutcome::Approved(_)
    ));
    assert!(matches!(
        s.client
            .check_and_record_spend(&s.agent, &s.destination, &s.token, &300),
        SpendOutcome::Approved(_)
    ));
    assert_eq!(s.client.get_spend_status().spent_today, 300);
}

#[test]
fn rejects_spend_to_destination_not_on_allowlist() {
    let s = setup();
    let stranger = Address::generate(&s.env);

    let outcome = s
        .client
        .check_and_record_spend(&s.agent, &stranger, &s.token, &50);

    assert_eq!(
        outcome,
        SpendOutcome::Rejected(RejectReason::DestinationNotAllowed)
    );
}

#[test]
fn rejects_every_spend_while_kill_switch_is_on() {
    let s = setup();
    s.client.set_kill_switch(&true);

    let outcome = s
        .client
        .check_and_record_spend(&s.agent, &s.destination, &s.token, &1);

    assert_eq!(
        outcome,
        SpendOutcome::Rejected(RejectReason::KillSwitchActive)
    );

    // Flipping it back off restores normal enforcement immediately.
    s.client.set_kill_switch(&false);
    let outcome = s
        .client
        .check_and_record_spend(&s.agent, &s.destination, &s.token, &1);
    assert!(matches!(outcome, SpendOutcome::Approved(_)));
}

#[test]
fn rejects_unregistered_agent_even_with_a_valid_signature() {
    let s = setup();
    let stranger = Address::generate(&s.env);

    // `mock_all_auths` means the signature check itself passes for any
    // address — this proves the allowlist-of-agents check, not the
    // signature check, is what blocks a spend request signed by someone
    // who was never registered as an agent.
    let outcome = s
        .client
        .check_and_record_spend(&stranger, &s.destination, &s.token, &1);

    assert_eq!(outcome, SpendOutcome::Rejected(RejectReason::UnknownAgent));
}

#[test]
fn rejects_spend_naming_a_different_token_than_the_policy() {
    let s = setup();
    let other_token = Address::generate(&s.env);

    let outcome = s
        .client
        .check_and_record_spend(&s.agent, &s.destination, &other_token, &1);

    assert_eq!(outcome, SpendOutcome::Rejected(RejectReason::WrongToken));
}

/// Deploys and initializes a contract like [`setup`], but governs either a
/// native Stellar Asset Contract or a plain contract address, and returns
/// the setup plus a second token address of the other kind.
fn setup_with_token_pair(governed_is_native: bool) -> (Setup<'static>, Address) {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(10 * DAY);

    let contract_id = env.register(BridleContract, ());
    let client = BridleContractClient::new(&env, &contract_id);

    let owner = Address::generate(&env);
    let agent = Address::generate(&env);
    let destination = Address::generate(&env);

    let native_token = env
        .register_stellar_asset_contract_v2(owner.clone())
        .address();
    let contract_token = Address::generate(&env);

    let (governed, wrong) = if governed_is_native {
        (native_token, contract_token)
    } else {
        (contract_token, native_token)
    };

    client.initialize(&owner, &agent, &governed, &1_000, &300);
    client.add_allowlist_entry(&destination, &symbol_short!("compute"));

    (
        Setup {
            env,
            client,
            owner,
            agent,
            token: governed,
            destination,
        },
        wrong,
    )
}

#[test]
fn rejects_wrong_token_for_native_and_contract_address_tokens() {
    for governed_is_native in [true, false] {
        let (s, wrong_token) = setup_with_token_pair(governed_is_native);

        // Move the counter off zero so any accidental write would show up.
        let approved = s
            .client
            .check_and_record_spend(&s.agent, &s.destination, &s.token, &100);
        assert!(matches!(approved, SpendOutcome::Approved(_)));
        let before = s.client.get_spend_status();
        assert_eq!(before.spent_today, 100);

        // Preview rejects the wrong token and leaves state untouched.
        let preview = s
            .client
            .preview_spend(&s.agent, &s.destination, &wrong_token, &50);
        assert_eq!(preview, SpendOutcome::Rejected(RejectReason::WrongToken));
        let after_preview = s.client.get_spend_status();
        assert_eq!(after_preview.spent_today, before.spent_today);
        assert_eq!(after_preview.period_start, before.period_start);

        // The real spend rejects it the same way and does not move the counter.
        let outcome = s
            .client
            .check_and_record_spend(&s.agent, &s.destination, &wrong_token, &50);
        assert_eq!(outcome, SpendOutcome::Rejected(RejectReason::WrongToken));
        let after_spend = s.client.get_spend_status();
        assert_eq!(after_spend.spent_today, before.spent_today);
        assert_eq!(after_spend.period_start, before.period_start);
    }
}

#[test]
fn kill_switch_takes_priority_over_wrong_token() {
    for governed_is_native in [true, false] {
        let (s, wrong_token) = setup_with_token_pair(governed_is_native);
        s.client
            .check_and_record_spend(&s.agent, &s.destination, &s.token, &100);
        let before = s.client.get_spend_status();

        s.client.set_kill_switch(&true);

        // Kill switch is checked before the token, so a wrong token while
        // the switch is on reports KillSwitchActive, for preview and spend.
        assert_eq!(
            s.client
                .preview_spend(&s.agent, &s.destination, &wrong_token, &50),
            SpendOutcome::Rejected(RejectReason::KillSwitchActive)
        );
        assert_eq!(
            s.client
                .check_and_record_spend(&s.agent, &s.destination, &wrong_token, &50),
            SpendOutcome::Rejected(RejectReason::KillSwitchActive)
        );
        let after = s.client.get_spend_status();
        assert_eq!(after.spent_today, before.spent_today);
    }
}

#[test]
fn rejects_zero_and_negative_amounts() {
    let s = setup();

    assert_eq!(
        s.client
            .check_and_record_spend(&s.agent, &s.destination, &s.token, &0),
        SpendOutcome::Rejected(RejectReason::InvalidAmount)
    );
    assert_eq!(
        s.client
            .check_and_record_spend(&s.agent, &s.destination, &s.token, &-10),
        SpendOutcome::Rejected(RejectReason::InvalidAmount)
    );
}

#[test]
fn daily_cap_resets_at_the_next_calendar_day() {
    let s = setup();

    s.client
        .check_and_record_spend(&s.agent, &s.destination, &s.token, &300);
    assert_eq!(s.client.get_spend_status().spent_today, 300);

    // Jump the ledger clock forward into the next calendar day.
    s.env.ledger().set_timestamp(11 * DAY);

    // The read path reports the reset without anyone having spent yet...
    let status = s.client.get_spend_status();
    assert_eq!(status.spent_today, 0);
    assert_eq!(status.remaining_today, 1_000);

    // ...and a full day's cap is available again for real spends, proving
    // the reset isn't just a read-side illusion.
    let outcome = s
        .client
        .check_and_record_spend(&s.agent, &s.destination, &s.token, &300);
    assert!(matches!(outcome, SpendOutcome::Approved(_)));
    assert_eq!(s.client.get_spend_status().spent_today, 300);
}

#[test]
fn daily_cap_does_not_reset_within_the_same_calendar_day() {
    let s = setup();

    s.client
        .check_and_record_spend(&s.agent, &s.destination, &s.token, &300);
    // Advance a few hours, still the same UTC day.
    s.env.ledger().set_timestamp(10 * DAY + 3600);

    assert_eq!(s.client.get_spend_status().spent_today, 300);
}

#[test]
fn owner_can_update_daily_cap() {
    let s = setup();
    s.client.update_daily_cap(&2_000);
    assert_eq!(s.client.get_policy().daily_cap, 2_000);
}

#[test]
fn lowering_daily_cap_below_todays_spend_clamps_remaining_to_zero_and_rejects_spends() {
    let s = setup();

    // Spend 900 of the 1_000 daily cap (three calls at the 300 per-call max).
    for _ in 0..3 {
        let outcome = s
            .client
            .check_and_record_spend(&s.agent, &s.destination, &s.token, &300);
        assert!(matches!(outcome, SpendOutcome::Approved(_)));
    }
    assert_eq!(s.client.get_spend_status().spent_today, 900);

    // The owner lowers the cap to 200, below today's 900 already spent.
    s.client.update_daily_cap(&200);

    // The status view must not underflow: remaining clamps to zero.
    let status = s.client.get_spend_status();
    assert_eq!(status.daily_cap, 200);
    assert_eq!(status.spent_today, 900);
    assert_eq!(status.remaining_today, 0);

    // Preview and real spend both reject the next spend for the daily cap,
    // even an amount of 1, without moving the counter.
    let preview = s
        .client
        .preview_spend(&s.agent, &s.destination, &s.token, &1);
    assert_eq!(
        preview,
        SpendOutcome::Rejected(RejectReason::ExceedsDailyCap)
    );
    let outcome = s
        .client
        .check_and_record_spend(&s.agent, &s.destination, &s.token, &1);
    assert_eq!(
        outcome,
        SpendOutcome::Rejected(RejectReason::ExceedsDailyCap)
    );
    let status = s.client.get_spend_status();
    assert_eq!(status.spent_today, 900);
    assert_eq!(status.remaining_today, 0);

    // The next UTC day resets the counter and the lower cap applies fresh.
    s.env.ledger().set_timestamp(11 * DAY);
    let status = s.client.get_spend_status();
    assert_eq!(status.spent_today, 0);
    assert_eq!(status.remaining_today, 200);

    let outcome = s
        .client
        .check_and_record_spend(&s.agent, &s.destination, &s.token, &150);
    match outcome {
        SpendOutcome::Approved(receipt) => {
            assert_eq!(receipt.spent_today, 150);
            assert_eq!(receipt.remaining_today, 50);
        }
        SpendOutcome::Rejected(reason) => panic!("expected approval, got {:?}", reason),
    }
    assert_eq!(s.client.get_spend_status().remaining_today, 50);
}

#[test]
fn lowering_daily_cap_to_todays_spend_clamps_remaining_to_zero() {
    let s = setup();

    s.client
        .check_and_record_spend(&s.agent, &s.destination, &s.token, &300);
    s.client.update_daily_cap(&300);

    let status = s.client.get_spend_status();
    assert_eq!(status.spent_today, 300);
    assert_eq!(status.remaining_today, 0);
    assert_eq!(
        s.client
            .preview_spend(&s.agent, &s.destination, &s.token, &1),
        SpendOutcome::Rejected(RejectReason::ExceedsDailyCap)
    );
    assert_eq!(
        s.client
            .check_and_record_spend(&s.agent, &s.destination, &s.token, &1),
        SpendOutcome::Rejected(RejectReason::ExceedsDailyCap)
    );
}

#[test]
fn agent_cannot_call_owner_only_functions() {
    let s = setup();

    // Mock only the agent's authorization, not the owner's, so
    // `owner.require_auth()` inside `update_daily_cap` has nothing valid
    // to check against — proving that holding the agent's key is not
    // enough to change policy, regardless of what the call claims.
    let result = s
        .client
        .mock_auths(&[MockAuth {
            address: &s.agent,
            invoke: &MockAuthInvoke {
                contract: &s.client.address,
                fn_name: "update_daily_cap",
                args: (2_000i128,).into_val(&s.env),
                sub_invokes: &[],
            },
        }])
        .try_update_daily_cap(&2_000);

    assert!(result.is_err());
    // Policy is unchanged.
    assert_eq!(s.client.get_policy().daily_cap, 1_000);
}

#[test]
fn agent_cannot_call_allowlist_management_either() {
    let s = setup();
    let destination2 = Address::generate(&s.env);

    // Same property as `agent_cannot_call_owner_only_functions`, exercised
    // against a second owner-only function to confirm it's not
    // `update_daily_cap`-specific: every owner-only function checks
    // `owner.require_auth()`, not "whoever the caller happens to be".
    let result = s
        .client
        .mock_auths(&[MockAuth {
            address: &s.agent,
            invoke: &MockAuthInvoke {
                contract: &s.client.address,
                fn_name: "remove_allowlist_entry",
                args: (destination2.clone(),).into_val(&s.env),
                sub_invokes: &[],
            },
        }])
        .try_remove_allowlist_entry(&destination2);
    assert!(result.is_err());
}

#[test]
fn owner_can_manage_the_allowlist() {
    let s = setup();
    let merchant = Address::generate(&s.env);

    s.client
        .add_allowlist_entry(&merchant, &symbol_short!("data"));
    assert_eq!(s.client.get_policy().allowlist.len(), 2);

    s.client.remove_allowlist_entry(&merchant);
    assert_eq!(s.client.get_policy().allowlist.len(), 1);

    // Removing it again fails — it's already gone.
    let result = s.client.try_remove_allowlist_entry(&merchant);
    assert!(result.is_err());
}

#[test]
fn owner_can_add_and_remove_a_second_agent_but_not_the_last_one() {
    let s = setup();
    let agent2 = Address::generate(&s.env);

    s.client.add_agent(&agent2);
    assert_eq!(s.client.get_policy().agents.len(), 2);

    s.client.remove_agent(&agent2);
    assert_eq!(s.client.get_policy().agents.len(), 1);

    // The one remaining agent can't be removed — that would brick spending.
    let result = s.client.try_remove_agent(&s.agent);
    assert!(result.is_err());
}

#[test]
fn ownership_transfer_moves_privileges_to_the_new_owner() {
    let s = setup();
    let new_owner = Address::generate(&s.env);

    s.client.transfer_ownership(&new_owner);
    // Proposing a transfer alone doesn't move anything yet.
    assert_eq!(s.client.get_policy().owner, s.owner);

    s.client.accept_ownership();
    assert_eq!(s.client.get_policy().owner, new_owner);

    // The old owner has lost every management privilege...
    let result = s
        .client
        .mock_auths(&[MockAuth {
            address: &s.owner,
            invoke: &MockAuthInvoke {
                contract: &s.client.address,
                fn_name: "update_daily_cap",
                args: (500i128,).into_val(&s.env),
                sub_invokes: &[],
            },
        }])
        .try_update_daily_cap(&500);
    assert!(result.is_err());

    // ...while the new owner has gained them.
    s.client.update_daily_cap(&500);
    assert_eq!(s.client.get_policy().daily_cap, 500);
}

#[test]
fn accept_ownership_fails_with_no_transfer_pending() {
    let s = setup();
    let result = s.client.try_accept_ownership();
    assert!(result.is_err());
}

#[test]
fn accept_ownership_requires_the_pending_owners_own_signature() {
    let s = setup();
    let new_owner = Address::generate(&s.env);
    s.client.transfer_ownership(&new_owner);

    // The current owner can't accept on the new owner's behalf.
    let result = s
        .client
        .mock_auths(&[MockAuth {
            address: &s.owner,
            invoke: &MockAuthInvoke {
                contract: &s.client.address,
                fn_name: "accept_ownership",
                args: ().into_val(&s.env),
                sub_invokes: &[],
            },
        }])
        .try_accept_ownership();
    assert!(result.is_err());
}

// ---------------------------------------------------------------------
// TTL / liveness
// ---------------------------------------------------------------------

use crate::storage::{INSTANCE_BUMP_THRESHOLD, INSTANCE_EXTEND_TO, LEDGERS_PER_DAY};
use soroban_sdk::testutils::storage::Instance as _;

fn instance_ttl(s: &Setup) -> u32 {
    s.env
        .as_contract(&s.client.address, || s.env.storage().instance().get_ttl())
}

/// Move the ledger forward by `ledgers` and the clock by the matching
/// number of seconds (5 s per ledger).
fn advance_ledgers(env: &Env, ledgers: u32) {
    env.ledger().with_mut(|l| {
        l.sequence_number += ledgers;
        l.timestamp += u64::from(ledgers) * 5;
    });
}

#[test]
fn initialize_extends_instance_ttl_to_the_full_amount() {
    let s = setup();
    assert_eq!(instance_ttl(&s), INSTANCE_EXTEND_TO);
}

#[test]
fn spend_extends_ttl_after_it_drops_below_the_threshold() {
    let s = setup();
    // 20 days later the TTL (30 days at init) is down to 10 days, below
    // the 15-day threshold.
    advance_ledgers(&s.env, 20 * LEDGERS_PER_DAY);
    assert_eq!(instance_ttl(&s), INSTANCE_EXTEND_TO - 20 * LEDGERS_PER_DAY);
    assert!(instance_ttl(&s) < INSTANCE_BUMP_THRESHOLD);

    s.client
        .check_and_record_spend(&s.agent, &s.destination, &s.token, &10);
    assert_eq!(instance_ttl(&s), INSTANCE_EXTEND_TO);
}

#[test]
fn rejected_spend_also_extends_ttl() {
    let s = setup();
    advance_ledgers(&s.env, 20 * LEDGERS_PER_DAY);
    let outcome = s
        .client
        .check_and_record_spend(&s.agent, &s.destination, &s.token, &1_000_000);
    assert!(matches!(outcome, SpendOutcome::Rejected(_)));
    assert_eq!(instance_ttl(&s), INSTANCE_EXTEND_TO);
}

#[test]
fn owner_update_extends_ttl_after_it_drops_below_the_threshold() {
    let s = setup();
    advance_ledgers(&s.env, 20 * LEDGERS_PER_DAY);
    s.client.update_per_call_max(&200);
    assert_eq!(instance_ttl(&s), INSTANCE_EXTEND_TO);

    advance_ledgers(&s.env, 20 * LEDGERS_PER_DAY);
    s.client.set_kill_switch(&true);
    assert_eq!(instance_ttl(&s), INSTANCE_EXTEND_TO);
}

#[test]
fn spend_does_not_pay_for_an_extension_above_the_threshold() {
    let s = setup();
    advance_ledgers(&s.env, LEDGERS_PER_DAY);
    s.client
        .check_and_record_spend(&s.agent, &s.destination, &s.token, &10);
    // Still 29 days left, above the 15-day threshold: not extended.
    assert_eq!(instance_ttl(&s), INSTANCE_EXTEND_TO - LEDGERS_PER_DAY);
}

#[test]
fn anyone_can_call_extend_ttl_without_auth() {
    let s = setup();
    advance_ledgers(&s.env, LEDGERS_PER_DAY);

    // No auths mocked at all: the keeper call must still succeed.
    s.env.set_auths(&[]);
    s.client.extend_ttl();
    assert_eq!(instance_ttl(&s), INSTANCE_EXTEND_TO);
    assert!(s.env.auths().is_empty());
}

#[test]
fn extend_ttl_fails_before_initialize() {
    let env = Env::default();
    let contract_id = env.register(BridleContract, ());
    let client = BridleContractClient::new(&env, &contract_id);
    assert!(client.try_extend_ttl().is_err());
}

#[test]
fn extend_ttl_is_idempotent_repeated_calls_leave_state_and_ttl_unchanged() {
    use soroban_sdk::testutils::Events as _;

    let s = setup();

    // Drop the TTL below the full amount so the first call actually
    // extends it, then confirm it settles at INSTANCE_EXTEND_TO.
    advance_ledgers(&s.env, LEDGERS_PER_DAY);
    s.env.set_auths(&[]);
    s.client.extend_ttl();
    assert_eq!(instance_ttl(&s), INSTANCE_EXTEND_TO);

    // Capture a full policy snapshot and spend status after the first call.
    // We use mock_all_auths only for the reads (get_policy, get_spend_status);
    // extend_ttl itself needs no auth and must pass with set_auths(&[]).
    s.env.mock_all_auths();
    let policy_before = s.client.get_policy();
    let status_before = s.client.get_spend_status();
    s.env.set_auths(&[]);

    // Call extend_ttl two more times in a row.
    for _ in 0..2 {
        s.env.events().all(); // consume any prior events
        s.client.extend_ttl();

        // TTL must still be at the full target.
        assert_eq!(instance_ttl(&s), INSTANCE_EXTEND_TO);

        // No events must have been emitted.
        assert!(
            s.env.events().all().events().is_empty(),
            "extend_ttl must not emit events"
        );

        // State must be identical to what it was after the first call.
        s.env.mock_all_auths();
        let policy_after = s.client.get_policy();
        let status_after = s.client.get_spend_status();
        s.env.set_auths(&[]);

        assert_eq!(policy_after.owner, policy_before.owner);
        assert_eq!(policy_after.agents, policy_before.agents);
        assert_eq!(policy_after.token, policy_before.token);
        assert_eq!(policy_after.daily_cap, policy_before.daily_cap);
        assert_eq!(policy_after.per_call_max, policy_before.per_call_max);
        assert_eq!(policy_after.kill_switch, policy_before.kill_switch);
        // AllowlistEntry doesn't derive Debug so we can't assert_eq! the
        // Vec directly; instead verify length and that every destination
        // present before is still present after.
        assert_eq!(
            policy_after.allowlist.len(),
            policy_before.allowlist.len(),
            "allowlist length changed"
        );
        for entry in policy_before.allowlist.iter() {
            assert!(
                policy_after
                    .allowlist
                    .iter()
                    .any(|e| e.destination == entry.destination),
                "allowlist entry disappeared after extend_ttl"
            );
        }
        assert_eq!(status_after.spent_today, status_before.spent_today);
        assert_eq!(status_after.period_start, status_before.period_start);
    }
}

// ---------------------------------------------------------------------
// List bounds
// ---------------------------------------------------------------------

use crate::errors::Error;
use crate::storage::{MAX_AGENTS, MAX_ALLOWLIST_ENTRIES};

#[test]
fn allowlist_refuses_entries_past_the_limit() {
    let s = setup();
    // `setup` already added one destination.
    for _ in 1..MAX_ALLOWLIST_ENTRIES {
        s.client
            .add_allowlist_entry(&Address::generate(&s.env), &symbol_short!("data"));
    }
    assert_eq!(s.client.get_policy().allowlist.len(), MAX_ALLOWLIST_ENTRIES);

    let result = s
        .client
        .try_add_allowlist_entry(&Address::generate(&s.env), &symbol_short!("data"));
    assert_eq!(result, Err(Ok(contract_error(Error::AllowlistFull))));
    assert_eq!(s.client.get_policy().allowlist.len(), MAX_ALLOWLIST_ENTRIES);

    // Removing one frees a slot again.
    s.client.remove_allowlist_entry(&s.destination);
    s.client
        .add_allowlist_entry(&Address::generate(&s.env), &symbol_short!("data"));
}

#[test]
fn full_allowlist_still_evaluates_spends_correctly() {
    let s = setup();
    let mut last = s.destination.clone();
    for _ in 1..MAX_ALLOWLIST_ENTRIES {
        last = Address::generate(&s.env);
        s.client.add_allowlist_entry(&last, &symbol_short!("data"));
    }

    // First and last entries are both found...
    for dest in [&s.destination, &last] {
        let outcome = s
            .client
            .check_and_record_spend(&s.agent, dest, &s.token, &100);
        assert!(matches!(outcome, SpendOutcome::Approved(_)));
    }
    // ...an unknown destination is still rejected...
    assert_eq!(
        s.client
            .check_and_record_spend(&s.agent, &Address::generate(&s.env), &s.token, &100),
        SpendOutcome::Rejected(RejectReason::DestinationNotAllowed)
    );
    // ...and the caps still apply.
    assert_eq!(
        s.client
            .check_and_record_spend(&s.agent, &last, &s.token, &301),
        SpendOutcome::Rejected(RejectReason::ExceedsPerCallMax)
    );
    assert_eq!(s.client.get_spend_status().spent_today, 200);
}

#[test]
fn agent_set_refuses_agents_past_the_limit() {
    let s = setup();
    for _ in 1..MAX_AGENTS {
        s.client.add_agent(&Address::generate(&s.env));
    }
    assert_eq!(s.client.get_policy().agents.len(), MAX_AGENTS);

    let result = s.client.try_add_agent(&Address::generate(&s.env));
    assert_eq!(result, Err(Ok(contract_error(Error::AgentLimitReached))));
    assert_eq!(s.client.get_policy().agents.len(), MAX_AGENTS);
}

/// The error a `try_` client call reports when the contract panics with
/// `panic_with_error!(env, e)`.
fn contract_error(e: Error) -> soroban_sdk::Error {
    soroban_sdk::Error::from_contract_error(e as u32)
}

// ---------------------------------------------------------------------
// Ownership transfer: cancel and expiry
// ---------------------------------------------------------------------

use crate::storage::OWNERSHIP_TRANSFER_EXPIRY_LEDGERS;

#[test]
fn owner_can_cancel_a_pending_transfer() {
    let s = setup();
    let new_owner = Address::generate(&s.env);
    s.client.transfer_ownership(&new_owner);

    s.client.cancel_ownership_transfer();

    // Nothing left to accept, and the owner is unchanged.
    assert_eq!(
        s.client.try_accept_ownership(),
        Err(Ok(contract_error(Error::NoPendingOwner)))
    );
    assert_eq!(s.client.get_policy().owner, s.owner);
}

#[test]
fn cancel_fails_with_no_transfer_pending() {
    let s = setup();
    assert_eq!(
        s.client.try_cancel_ownership_transfer(),
        Err(Ok(contract_error(Error::NoPendingOwner)))
    );
}

#[test]
fn only_the_owner_can_cancel_a_pending_transfer() {
    let s = setup();
    let new_owner = Address::generate(&s.env);
    s.client.transfer_ownership(&new_owner);

    // The pending owner (or anyone else) can't cancel it.
    let result = s
        .client
        .mock_auths(&[MockAuth {
            address: &new_owner,
            invoke: &MockAuthInvoke {
                contract: &s.client.address,
                fn_name: "cancel_ownership_transfer",
                args: ().into_val(&s.env),
                sub_invokes: &[],
            },
        }])
        .try_cancel_ownership_transfer();
    assert!(result.is_err());

    // The proposal is still there and can still be accepted.
    s.client.accept_ownership();
    assert_eq!(s.client.get_policy().owner, new_owner);
}

#[test]
fn pending_transfer_can_be_accepted_up_to_its_expiry_ledger() {
    let s = setup();
    let new_owner = Address::generate(&s.env);
    s.client.transfer_ownership(&new_owner);

    advance_ledgers(&s.env, OWNERSHIP_TRANSFER_EXPIRY_LEDGERS);
    s.client.accept_ownership();
    assert_eq!(s.client.get_policy().owner, new_owner);
}

#[test]
fn accept_after_expiry_fails_and_keeps_the_old_owner() {
    let s = setup();
    let new_owner = Address::generate(&s.env);
    s.client.transfer_ownership(&new_owner);

    advance_ledgers(&s.env, OWNERSHIP_TRANSFER_EXPIRY_LEDGERS + 1);
    assert_eq!(
        s.client.try_accept_ownership(),
        Err(Ok(contract_error(Error::PendingOwnerExpired)))
    );
    assert_eq!(s.client.get_policy().owner, s.owner);

    // An expired proposal can still be cleared by the owner.
    s.client.cancel_ownership_transfer();
    assert_eq!(
        s.client.try_accept_ownership(),
        Err(Ok(contract_error(Error::NoPendingOwner)))
    );
}

#[test]
fn proposing_again_restarts_the_expiry_clock() {
    let s = setup();
    let new_owner = Address::generate(&s.env);
    s.client.transfer_ownership(&new_owner);

    advance_ledgers(&s.env, OWNERSHIP_TRANSFER_EXPIRY_LEDGERS);
    s.client.transfer_ownership(&new_owner);
    advance_ledgers(&s.env, OWNERSHIP_TRANSFER_EXPIRY_LEDGERS);

    s.client.accept_ownership();
    assert_eq!(s.client.get_policy().owner, new_owner);
}

#[test]
fn transfer_proposal_event_carries_the_expiry_ledger() {
    use crate::events::OwnershipTransferProposed;
    use soroban_sdk::{testutils::Events as _, Event};

    let s = setup();
    let new_owner = Address::generate(&s.env);
    let start = s.env.ledger().sequence();
    s.client.transfer_ownership(&new_owner);

    let expected = OwnershipTransferProposed {
        current_owner: s.owner.clone(),
        pending_owner: new_owner.clone(),
        expires_at_ledger: start + OWNERSHIP_TRANSFER_EXPIRY_LEDGERS,
    };
    let events = s.env.events().all();
    let last = events.events().last().unwrap().clone();
    assert_eq!(last, expected.to_xdr(&s.env, &s.client.address));
}

// ---------------------------------------------------------------------
// preview_spend
// ---------------------------------------------------------------------

/// Preview a spend, check it changed nothing, then make the real call and
/// check both returned the same outcome. Returns that outcome.
fn preview_then_spend(
    s: &Setup,
    agent: &Address,
    destination: &Address,
    token: &Address,
    amount: i128,
) -> SpendOutcome {
    use soroban_sdk::testutils::Events as _;

    let before = s.client.get_spend_status();
    let ttl_before = instance_ttl(s);

    let preview = s.client.preview_spend(agent, destination, token, &amount);
    assert!(
        s.env.events().all().events().is_empty(),
        "preview_spend must not emit events"
    );
    let after = s.client.get_spend_status();
    assert_eq!(after.spent_today, before.spent_today);
    assert_eq!(after.period_start, before.period_start);
    assert_eq!(instance_ttl(s), ttl_before);

    let actual = s
        .client
        .check_and_record_spend(agent, destination, token, &amount);
    // The real call always emits exactly one spend_* event, which shows
    // the empty-events check above is not vacuous.
    assert_eq!(s.env.events().all().events().len(), 1);
    assert_eq!(preview, actual);
    actual
}

#[test]
fn preview_matches_the_real_decision_for_every_outcome() {
    let s = setup();
    let stranger = Address::generate(&s.env);
    let other_token = Address::generate(&s.env);

    // Approved.
    assert!(matches!(
        preview_then_spend(&s, &s.agent, &s.destination, &s.token, 300),
        SpendOutcome::Approved(_)
    ));
    // Each rejection reason.
    let cases = [
        (
            s.agent.clone(),
            s.destination.clone(),
            s.token.clone(),
            0,
            RejectReason::InvalidAmount,
        ),
        (
            stranger.clone(),
            s.destination.clone(),
            s.token.clone(),
            1,
            RejectReason::UnknownAgent,
        ),
        (
            s.agent.clone(),
            s.destination.clone(),
            other_token,
            1,
            RejectReason::WrongToken,
        ),
        (
            s.agent.clone(),
            stranger.clone(),
            s.token.clone(),
            1,
            RejectReason::DestinationNotAllowed,
        ),
        (
            s.agent.clone(),
            s.destination.clone(),
            s.token.clone(),
            301,
            RejectReason::ExceedsPerCallMax,
        ),
    ];
    for (agent, dest, token, amount, reason) in cases {
        assert_eq!(
            preview_then_spend(&s, &agent, &dest, &token, amount),
            SpendOutcome::Rejected(reason)
        );
    }

    // Fill up the day, then go one over.
    preview_then_spend(&s, &s.agent, &s.destination, &s.token, 300);
    preview_then_spend(&s, &s.agent, &s.destination, &s.token, 300);
    assert_eq!(
        preview_then_spend(&s, &s.agent, &s.destination, &s.token, 101),
        SpendOutcome::Rejected(RejectReason::ExceedsDailyCap)
    );
    // Exactly to the cap is still fine.
    assert!(matches!(
        preview_then_spend(&s, &s.agent, &s.destination, &s.token, 100),
        SpendOutcome::Approved(_)
    ));

    s.client.set_kill_switch(&true);
    assert_eq!(
        preview_then_spend(&s, &s.agent, &s.destination, &s.token, 1),
        SpendOutcome::Rejected(RejectReason::KillSwitchActive)
    );
}

#[test]
fn preview_sees_the_day_rollover_without_writing_it() {
    let s = setup();
    s.client
        .check_and_record_spend(&s.agent, &s.destination, &s.token, &300);
    s.env.ledger().set_timestamp(11 * DAY);

    let preview = s
        .client
        .preview_spend(&s.agent, &s.destination, &s.token, &300);
    match preview {
        SpendOutcome::Approved(r) => assert_eq!(r.spent_today, 300),
        other => panic!("expected approval, got {:?}", other),
    }
}

#[test]
fn preview_needs_no_auth() {
    let s = setup();
    s.env.set_auths(&[]);
    let outcome = s
        .client
        .preview_spend(&s.agent, &s.destination, &s.token, &10);
    assert!(matches!(outcome, SpendOutcome::Approved(_)));
}

#[test]
fn preview_fails_before_initialize() {
    let env = Env::default();
    let contract_id = env.register(BridleContract, ());
    let client = BridleContractClient::new(&env, &contract_id);
    let a = Address::generate(&env);
    assert!(client.try_preview_spend(&a, &a, &a, &1).is_err());
}

// ---------------------------------------------------------------------
// is_agent
// ---------------------------------------------------------------------

#[test]
fn is_agent_true_for_registered_agents() {
    let s = setup();
    assert!(s.client.is_agent(&s.agent));

    let second = Address::generate(&s.env);
    s.client.add_agent(&second);
    assert!(s.client.is_agent(&second));
    assert!(s.client.is_agent(&s.agent));
}

#[test]
fn is_agent_false_for_unregistered_addresses() {
    let s = setup();
    assert!(!s.client.is_agent(&Address::generate(&s.env)));
    // Other roles are not agents.
    assert!(!s.client.is_agent(&s.owner));
    assert!(!s.client.is_agent(&s.destination));
    assert!(!s.client.is_agent(&s.token));
}

#[test]
fn is_agent_false_after_agent_removed() {
    let s = setup();
    let second = Address::generate(&s.env);
    s.client.add_agent(&second);

    s.client.remove_agent(&s.agent);
    assert!(!s.client.is_agent(&s.agent));
    assert!(s.client.is_agent(&second));

    // Re-adding restores membership.
    s.client.add_agent(&s.agent);
    assert!(s.client.is_agent(&s.agent));
}

#[test]
fn is_agent_needs_no_auth_and_changes_nothing() {
    use soroban_sdk::testutils::Events as _;

    let s = setup();
    // Let the instance TTL fall below the bump threshold, so a read that
    // wrongly bumped it would be visible.
    advance_ledgers(&s.env, INSTANCE_EXTEND_TO - INSTANCE_BUMP_THRESHOLD + 1);
    let ttl_before = instance_ttl(&s);
    let agents_before = s.client.get_policy().agents;

    // No auths mocked: a read must not call require_auth.
    s.env.set_auths(&[]);
    assert!(s.client.is_agent(&s.agent));

    assert!(s.env.auths().is_empty());
    assert!(s.env.events().all().events().is_empty());
    assert_eq!(instance_ttl(&s), ttl_before);
    assert_eq!(s.client.get_policy().agents, agents_before);
}

#[test]
fn is_agent_fails_before_initialize() {
    let env = Env::default();
    let contract_id = env.register(BridleContract, ());
    let client = BridleContractClient::new(&env, &contract_id);
    let result = client.try_is_agent(&Address::generate(&env));
    assert_eq!(result, Err(Ok(contract_error(Error::NotInitialized))));
}

// ---------------------------------------------------------------------
// Version info
// ---------------------------------------------------------------------

#[test]
fn version_reports_the_crate_version_and_interface_revision() {
    let env = Env::default();
    // Works before initialize: off-chain code checks it first.
    let contract_id = env.register(BridleContract, ());
    let client = BridleContractClient::new(&env, &contract_id);

    assert_eq!(
        client.version(),
        soroban_sdk::String::from_str(&env, env!("CARGO_PKG_VERSION"))
    );
    assert_eq!(client.supported_interface(), 3);
    assert_eq!(client.supported_interface(), crate::INTERFACE_VERSION);
}

#[test]
fn allowlist_full_remove_one_add_one() {
    let s = setup();
    // `setup` already added one destination.
    for _ in 1..MAX_ALLOWLIST_ENTRIES {
        s.client
            .add_allowlist_entry(&Address::generate(&s.env), &symbol_short!("data"));
    }
    assert_eq!(s.client.get_policy().allowlist.len(), MAX_ALLOWLIST_ENTRIES);

    // At the limit, adding another entry returns `AllowlistFull`.
    let result = s
        .client
        .try_add_allowlist_entry(&Address::generate(&s.env), &symbol_short!("data"));
    assert_eq!(result, Err(Ok(contract_error(Error::AllowlistFull))));
    assert_eq!(s.client.get_policy().allowlist.len(), MAX_ALLOWLIST_ENTRIES);

    // Removing one entry frees a slot; adding one succeeds and keeps the
    // list length at `MAX_ALLOWLIST_ENTRIES` without off-by-one errors.
    s.client.remove_allowlist_entry(&s.destination);
    assert_eq!(
        s.client.get_policy().allowlist.len(),
        MAX_ALLOWLIST_ENTRIES - 1
    );

    let replacement = Address::generate(&s.env);
    s.client
        .add_allowlist_entry(&replacement, &symbol_short!("data"));
    assert_eq!(s.client.get_policy().allowlist.len(), MAX_ALLOWLIST_ENTRIES);
    assert!(s
        .client
        .get_policy()
        .allowlist
        .iter()
        .any(|entry| entry.destination == replacement));
}

// ---------------------------------------------------------------------
// Batch allowlist adds (#91).
// ---------------------------------------------------------------------

use crate::storage::AllowlistEntry;

fn entries(env: &Env, n: u32) -> soroban_sdk::Vec<AllowlistEntry> {
    let mut v = soroban_sdk::Vec::new(env);
    for _ in 0..n {
        v.push_back(AllowlistEntry {
            destination: Address::generate(env),
            category: symbol_short!("data"),
        });
    }
    v
}

#[test]
fn batch_add_stores_every_entry_and_emits_one_event_each() {
    use soroban_sdk::testutils::Events as _;
    let s = setup();
    let batch = entries(&s.env, 3);
    s.client.add_allowlist_entries(&batch);

    assert_eq!(s.env.events().all().events().len(), 3);
    let allowlist = s.client.get_policy().allowlist;
    assert_eq!(allowlist.len(), 4);
    for entry in batch.iter() {
        assert!(allowlist.iter().any(|e| e.destination == entry.destination));
    }
}

#[test]
fn batch_add_is_all_or_nothing_on_a_duplicate() {
    let s = setup();
    let mut batch = entries(&s.env, 2);
    batch.push_back(AllowlistEntry {
        destination: s.destination.clone(),
        category: symbol_short!("data"),
    });
    let result = s.client.try_add_allowlist_entries(&batch);
    assert_eq!(
        result,
        Err(Ok(contract_error(Error::DestinationAlreadyAllowed)))
    );
    assert_eq!(s.client.get_policy().allowlist.len(), 1);

    // A destination repeated inside the batch is rejected the same way.
    let mut batch = entries(&s.env, 1);
    batch.push_back(batch.get(0).unwrap());
    let result = s.client.try_add_allowlist_entries(&batch);
    assert_eq!(
        result,
        Err(Ok(contract_error(Error::DestinationAlreadyAllowed)))
    );
    assert_eq!(s.client.get_policy().allowlist.len(), 1);
}

#[test]
fn batch_add_enforces_the_allowlist_limit_atomically() {
    let s = setup();
    // `setup` already added one destination, so one more than this overflows.
    let too_many = entries(&s.env, MAX_ALLOWLIST_ENTRIES);
    let result = s.client.try_add_allowlist_entries(&too_many);
    assert_eq!(result, Err(Ok(contract_error(Error::AllowlistFull))));
    assert_eq!(s.client.get_policy().allowlist.len(), 1);

    s.client
        .add_allowlist_entries(&entries(&s.env, MAX_ALLOWLIST_ENTRIES - 1));
    assert_eq!(s.client.get_policy().allowlist.len(), MAX_ALLOWLIST_ENTRIES);
}

#[test]
fn i128_extremes_approved_spend_and_overflow_rejected() {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(10 * DAY);

    let contract_id = env.register(BridleContract, ());
    let client = BridleContractClient::new(&env, &contract_id);

    let owner = Address::generate(&env);
    let agent = Address::generate(&env);
    let token = Address::generate(&env);
    let destination = Address::generate(&env);

    client.initialize(
        &owner,
        &agent,
        &token,
        &i128::MAX,
        &i128::MAX,
    );
    client.add_allowlist_entry(&destination, &symbol_short!("pay"));

    let outcome = client.check_and_record_spend(&agent, &destination, &token, &i128::MAX);
    match outcome {
        SpendOutcome::Approved(receipt) => {
            assert_eq!(receipt.spent_today, i128::MAX);
            assert_eq!(receipt.remaining_today, 0);
        }
        SpendOutcome::Rejected(reason) => panic!("expected approval, got {:?}", reason),
    }

    let status = client.get_spend_status();
    assert_eq!(status.spent_today, i128::MAX);
    assert_eq!(status.remaining_today, 0);
    assert_eq!(status.daily_cap, i128::MAX);

    // checked_add(i128::MAX, 1) overflows i128 and must be rejected, not trapped.
    let outcome = client.check_and_record_spend(&agent, &destination, &token, &1i128);
    assert_eq!(outcome, SpendOutcome::Rejected(RejectReason::ExceedsDailyCap));

    let status = client.get_spend_status();
    assert_eq!(status.spent_today, i128::MAX);
}

#[test]
fn i128_extreme_negative_and_min_amount_rejected_without_trap() {
    let s = setup();

    assert_eq!(
        s.client
            .check_and_record_spend(&s.agent, &s.destination, &s.token, &i128::MIN),
        SpendOutcome::Rejected(RejectReason::InvalidAmount)
    );

    // After a positive spend, MIN amount is still InvalidAmount (no arithmetic trap).
    let _ = s
        .client
        .check_and_record_spend(&s.agent, &s.destination, &s.token, &100);
    assert_eq!(
        s.client
            .check_and_record_spend(&s.agent, &s.destination, &s.token, &i128::MIN),
        SpendOutcome::Rejected(RejectReason::InvalidAmount)
    );
}

#[test]
fn lowering_cap_below_spent_keeps_negative_remaining_without_overflow() {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(10 * DAY);

    let contract_id = env.register(BridleContract, ());
    let client = BridleContractClient::new(&env, &contract_id);

    let owner = Address::generate(&env);
    let agent = Address::generate(&env);
    let token = Address::generate(&env);
    let destination = Address::generate(&env);

    client.initialize(&owner, &agent, &token, &i128::MAX, &i128::MAX);
    client.add_allowlist_entry(&destination, &symbol_short!("pay"));
    client.check_and_record_spend(&agent, &destination, &token, &i128::MAX);

    client.update_daily_cap(&1i128);
    let status = client.get_spend_status();
    assert_eq!(status.daily_cap, 1);
    assert_eq!(status.spent_today, i128::MAX);
    assert_eq!(status.remaining_today, 1i128 - i128::MAX);
}

#[test]
fn day_start_at_u64_max_does_not_overflow() {
    use crate::policy::{day_start, SECONDS_PER_DAY};

    let ts = u64::MAX;
    let start = day_start(ts);
    assert_eq!(start, (ts / SECONDS_PER_DAY) * SECONDS_PER_DAY);
    assert!(start <= ts);
    assert!(ts - start < SECONDS_PER_DAY);
}
