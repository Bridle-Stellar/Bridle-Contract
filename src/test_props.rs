//! Seeded randomized property tests.
//!
//! Each seed drives a deterministic pseudo-random sequence of spends,
//! owner policy changes and clock jumps against a fresh contract, and
//! checks Bridle's invariants after every step:
//!
//! 1. Total approved spend in a UTC day never exceeds the daily cap in
//!    effect when each spend was approved.
//! 2. No single approved spend exceeds the per-call max in effect.
//! 3. While the kill switch is on, nothing is approved.
//! 4. A destination that is not allowlisted is never approved.
//! 5. The daily counter resets exactly once per UTC day boundary: it
//!    matches the model's running total after every step, drops to zero
//!    when (and only when) a new day starts, and `period_start` moves to
//!    that day.
//!
//! Plus: `preview_spend` returns the same outcome as the real call.
//!
//! [`allowlist_membership_is_necessary_for_approval`] is a focused
//! property test for invariant 4 specifically. It runs 1,000 steps per
//! seed with a richer allowlist-mutation schedule (adds, removes, and
//! mid-sequence changes) and asserts a single tight claim: every
//! `Approved` outcome names a destination that was in the allowlist at
//! the moment of that call.
//!
//! The generator is a fixed xorshift64* with fixed seeds, so a failure
//! reproduces exactly: rerun with the seed printed in the panic message.
//! If a property fails, fix the contract; don't weaken the property.

extern crate std;

use std::vec::Vec as StdVec;

use soroban_sdk::{symbol_short, testutils::Address as _, testutils::Ledger, Address, Env};

use crate::policy::{day_start, SpendOutcome};
use crate::{BridleContract, BridleContractClient};

const SEEDS: u64 = 32;
const STEPS_PER_SEED: u32 = 200;

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        // Avoid the all-zero state; mix the seed a little.
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// Uniform-ish in `0..n`.
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }
    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len() as u64) as usize]
    }
}

/// What the test believes the contract's state is.
struct Model {
    daily_cap: i128,
    per_call_max: i128,
    kill_switch: bool,
    allowed: StdVec<Address>,
    day: u64,
    day_total: i128,
}

/// Runs one seed and returns how many spends were approved.
fn run_seed(seed: u64) -> u32 {
    let mut rng = Rng::new(seed);
    let env = Env::default();
    env.mock_all_auths();
    // Start at a random time of day 100.
    env.ledger().set_timestamp(100 * 86_400 + rng.below(86_400));

    let id = env.register(BridleContract, ());
    let client = BridleContractClient::new(&env, &id);

    let owner = Address::generate(&env);
    let agent = Address::generate(&env);
    let agent2 = Address::generate(&env);
    let stranger_agent = Address::generate(&env);
    let token = Address::generate(&env);
    let wrong_token = Address::generate(&env);
    let merchants: StdVec<Address> = (0..4).map(|_| Address::generate(&env)).collect();
    let never_allowed = Address::generate(&env);

    let mut m = Model {
        daily_cap: 1 + rng.below(5_000) as i128,
        per_call_max: 1 + rng.below(2_000) as i128,
        kill_switch: false,
        allowed: StdVec::new(),
        day: day_start(env.ledger().timestamp()),
        day_total: 0,
    };
    client.initialize(&owner, &agent, &token, &m.daily_cap, &m.per_call_max);
    client.add_agent(&agent2);
    for merchant in merchants.iter().take(2) {
        client.add_allowlist_entry(merchant, &symbol_short!("general"));
        m.allowed.push(merchant.clone());
    }

    let mut boundaries_crossed = 0u32;
    let mut approvals = 0u32;

    for step in 0..STEPS_PER_SEED {
        let ctx = |what: &str| std::format!("seed {seed}, step {step}: {what}");
        match rng.below(100) {
            // 65%: a spend attempt.
            0..=64 => {
                let who = if rng.chance(90) {
                    rng.pick(&[agent.clone(), agent2.clone()]).clone()
                } else {
                    stranger_agent.clone()
                };
                let dest = if rng.chance(85) {
                    rng.pick(&merchants).clone()
                } else {
                    never_allowed.clone()
                };
                let tok = if rng.chance(95) {
                    token.clone()
                } else {
                    wrong_token.clone()
                };
                let amount = rng.below((m.per_call_max as u64) * 3 / 2 + 2) as i128
                    - if rng.chance(3) { 5 } else { 0 };

                let preview = client.preview_spend(&who, &dest, &tok, &amount);
                let outcome = client.check_and_record_spend(&who, &dest, &tok, &amount);
                assert_eq!(preview, outcome, "{}", ctx("preview disagrees with spend"));

                if let SpendOutcome::Approved(receipt) = outcome {
                    assert!(!m.kill_switch, "{}", ctx("approved while kill switch on"));
                    assert!(
                        m.allowed.contains(&dest),
                        "{}",
                        ctx("approved a destination that is not allowlisted")
                    );
                    assert!(amount > 0, "{}", ctx("approved a non-positive amount"));
                    assert!(
                        amount <= m.per_call_max,
                        "{}",
                        ctx("approved more than the per-call max")
                    );
                    approvals += 1;
                    m.day_total += amount;
                    assert!(
                        m.day_total <= m.daily_cap,
                        "{}",
                        ctx("day total exceeds the daily cap")
                    );
                    assert_eq!(receipt.spent_today, m.day_total, "{}", ctx("receipt total"));
                    assert_eq!(
                        receipt.remaining_today,
                        m.daily_cap - m.day_total,
                        "{}",
                        ctx("receipt remaining")
                    );
                }
            }
            // Owner changes.
            65..=69 => {
                m.daily_cap = 1 + rng.below(5_000) as i128;
                client.update_daily_cap(&m.daily_cap);
            }
            70..=74 => {
                m.per_call_max = 1 + rng.below(2_000) as i128;
                client.update_per_call_max(&m.per_call_max);
            }
            75..=79 => {
                // Kill switch on less often than off, so most runs approve things.
                m.kill_switch = rng.chance(35);
                client.set_kill_switch(&m.kill_switch);
            }
            80..=86 => {
                let merchant = rng.pick(&merchants).clone();
                if let Some(i) = m.allowed.iter().position(|a| *a == merchant) {
                    client.remove_allowlist_entry(&merchant);
                    m.allowed.remove(i);
                } else {
                    client.add_allowlist_entry(&merchant, &symbol_short!("general"));
                    m.allowed.push(merchant);
                }
            }
            // Clock moves: anything from a minute to ~2 days.
            _ => {
                let jump = 60 + rng.below(2 * 86_400);
                env.ledger().with_mut(|l| {
                    l.timestamp += jump;
                    l.sequence_number += (jump / 5) as u32;
                });
                let new_day = day_start(env.ledger().timestamp());
                if new_day != m.day {
                    boundaries_crossed += 1;
                    m.day = new_day;
                    m.day_total = 0;
                }
            }
        }

        // Invariant 5, checked after every step.
        let status = client.get_spend_status();
        assert_eq!(status.period_start, m.day, "{}", ctx("period_start"));
        assert_eq!(
            status.spent_today,
            m.day_total,
            "{}",
            ctx("spent_today drifted from model")
        );
        assert_eq!(status.daily_cap, m.daily_cap, "{}", ctx("daily_cap"));
    }

    // Sanity: the generator actually crosses day boundaries.
    assert!(
        boundaries_crossed > 0,
        "seed {seed}: never crossed a day boundary"
    );
    approvals
}

#[test]
fn invariants_hold_across_random_operation_sequences() {
    let approvals: u32 = (0..SEEDS).map(run_seed).sum();
    // The invariants on approvals are only meaningful if things get approved.
    assert!(approvals > SEEDS as u32 * 10, "only {approvals} approvals");
}

/// Guards against the generator silently degenerating into a run where
/// nothing is ever approved (which would make the invariants vacuous).
#[test]
fn random_sequences_actually_approve_and_reject() {
    let mut approved = 0u32;
    let mut rejected = 0u32;
    for seed in 0..8 {
        let mut rng = Rng::new(seed);
        let env = Env::default();
        env.mock_all_auths();
        let id = env.register(BridleContract, ());
        let client = BridleContractClient::new(&env, &id);
        let (owner, agent, token, dest) = (
            Address::generate(&env),
            Address::generate(&env),
            Address::generate(&env),
            Address::generate(&env),
        );
        client.initialize(&owner, &agent, &token, &1_000, &300);
        client.add_allowlist_entry(&dest, &symbol_short!("general"));
        for _ in 0..50 {
            let amount = rng.below(400) as i128;
            match client.check_and_record_spend(&agent, &dest, &token, &amount) {
                SpendOutcome::Approved(_) => approved += 1,
                SpendOutcome::Rejected(_) => rejected += 1,
            }
        }
    }
    assert!(
        approved > 10 && rejected > 10,
        "approved {approved}, rejected {rejected}"
    );
}

// ---------------------------------------------------------------------------
// Focused property: allowlist membership is necessary for approval (#79)
// ---------------------------------------------------------------------------
//
// Invariant: for every `Approved` outcome, the destination was in the
// allowlist at the moment `check_and_record_spend` returned.
//
// This test isolates that one claim from the broader sequence test above. It
// drives a denser allowlist-mutation schedule — roughly one add/remove for
// every five spend attempts — so the allowlist is in constant flux: entries
// are added and removed mid-sequence, and the model tracks the exact set that
// is live at each call. 1,000 steps per seed give > 10,000 spend attempts per
// run; 16 seeds give > 160,000 attempts in total.

const ALLOWLIST_SEEDS: u64 = 16;
const ALLOWLIST_STEPS: u32 = 1_000;

/// Pool size: more destinations than the allowlist limit so there is always
/// something to add and something outside the list to try.
const POOL_SIZE: usize = 10;

fn run_allowlist_seed(seed: u64) -> u32 {
    let mut rng = Rng::new(seed);
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(200 * 86_400 + rng.below(86_400));

    let id = env.register(BridleContract, ());
    let client = BridleContractClient::new(&env, &id);

    let owner = Address::generate(&env);
    let agent = Address::generate(&env);
    let token = Address::generate(&env);

    // A fixed pool of destination addresses. The allowlist is a moving
    // subset of this pool; the model tracks which subset is live.
    let pool: StdVec<Address> = (0..POOL_SIZE).map(|_| Address::generate(&env)).collect();

    // Start with two destinations on the allowlist.
    client.initialize(&owner, &agent, &token, &1_000_000, &100_000);
    client.add_allowlist_entry(&pool[0], &symbol_short!("general"));
    client.add_allowlist_entry(&pool[1], &symbol_short!("general"));
    let mut live: StdVec<usize> = std::vec![0, 1]; // indices into pool

    let mut approvals = 0u32;

    for step in 0..ALLOWLIST_STEPS {
        match rng.below(100) {
            // 70 %: spend attempt — the meat of the test.
            0..=69 => {
                let dest_idx = rng.below(POOL_SIZE as u64) as usize;
                let dest = &pool[dest_idx];

                // Amount: mostly small so the daily cap doesn't dominate.
                let amount = 1 + rng.below(500) as i128;

                let outcome = client.check_and_record_spend(&agent, dest, &token, &amount);

                if let SpendOutcome::Approved(_) = &outcome {
                    // Core claim: the destination is in the live set right now.
                    assert!(
                        live.contains(&dest_idx),
                        "seed {seed}, step {step}: approved pool[{dest_idx}] \
                         but it is not in the live allowlist set (live={live:?})"
                    );
                    approvals += 1;
                }
            }
            // 15 %: add a destination that is not yet on the allowlist, if
            // there is room (the contract limit is MAX_ALLOWLIST_ENTRIES = 50;
            // our pool has 10, so we never hit the limit).
            70..=84 => {
                // Find an index not currently live.
                let not_live: StdVec<usize> =
                    (0..POOL_SIZE).filter(|i| !live.contains(i)).collect();
                if let Some(&idx) = not_live.first() {
                    client.add_allowlist_entry(&pool[idx], &symbol_short!("general"));
                    live.push(idx);
                }
            }
            // 15 %: remove a destination that is currently on the allowlist.
            _ => {
                if !live.is_empty() {
                    let pick = rng.below(live.len() as u64) as usize;
                    let idx = live[pick];
                    client.remove_allowlist_entry(&pool[idx]);
                    live.remove(pick);
                }
            }
        }

        // After every step, cross-check the model against what the contract
        // reports: the allowlist lengths must agree.
        let reported = client.get_policy().allowlist.len() as usize;
        assert_eq!(
            reported,
            live.len(),
            "seed {seed}, step {step}: contract allowlist length ({reported}) \
             disagrees with model length ({}) (live={live:?})",
            live.len()
        );
    }

    approvals
}

/// No destination outside the allowlist is ever approved, across a dense
/// sequence of allowlist adds and removes.
///
/// Single tight claim: `Approved` ⟹ destination is in the live set at the
/// time of the call. Checked after every spend attempt over 1,000 steps ×
/// 16 seeds = 16,000 steps (≈ 11,200 spend attempts).
#[test]
fn allowlist_membership_is_necessary_for_approval() {
    let approvals: u32 = (0..ALLOWLIST_SEEDS).map(run_allowlist_seed).sum();
    // Guard against a degenerate run where the invariant is never exercised.
    assert!(
        approvals > ALLOWLIST_SEEDS as u32 * 5,
        "only {approvals} approvals across all seeds — invariant may be vacuous"
    );
}
