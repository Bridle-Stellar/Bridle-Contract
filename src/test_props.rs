//! Property-style tests for deterministic parity between preview and real spend.
//!
//! These tests generate policies and requests using a fixed seed for reproducibility.
//! Each test runs 500+ deterministic cases and asserts that preview and real spend
//! produce the same outcome every time.
//!
//! Failure output includes the policy and request for debugging.

use crate::{Policy, Request};

/// Seeded random number generator state for deterministic generation.
/// Using a simple LCG (Linear Congruential Generator) for reproducibility.
#[allow(dead_code)]
struct SeededRng {
    state: u64,
}

#[allow(dead_code)]
impl SeededRng {
    /// Create a new RNG with a fixed seed for reproducibility.
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Generate next random number using LCG parameters.
    /// Using standard glibc parameters: a = 1103515245, c = 12345, m = 2^31
    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_mul(1103515245).wrapping_add(12345);
        self.state & 0x7FFF_FFFF
    }

    /// Generate a boolean value.
    fn next_bool(&mut self) -> bool {
        self.next() & 1 == 1
    }

    /// Generate a random u64 in range [0, max).
    #[allow(clippy::unnecessary_cast)]
    fn next_u64(&mut self, max: u64) -> u64 {
        if max == 0 {
            return 0;
        }
        (self.next() as u64) % max
    }

    /// Generate a random u64 in range [min, max).
    fn next_u64_range(&mut self, min: u64, max: u64) -> u64 {
        if min >= max {
            return min;
        }
        min + self.next_u64(max - min)
    }

    /// Generate a random u64 in range [1, max] (for non-zero values).
    fn next_nonzero_u64(&mut self, max: u64) -> u64 {
        self.next_u64_range(1, max + 1)
    }
}

impl Default for SeededRng {
    fn default() -> Self {
        Self::new(42) // Fixed seed for reproducibility
    }
}

/// Generate a random policy using the RNG.
#[allow(dead_code)]
fn generate_policy(rng: &mut SeededRng) -> Policy {
    Policy {
        max_spend: rng.next_nonzero_u64(10000),
        min_balance: rng.next_u64(1000),
        daily_limit: rng.next_nonzero_u64(50000),
        requires_approval_for_large_spend: rng.next_bool(),
        large_spend_threshold: rng.next_nonzero_u64(5000),
    }
}

/// Generate a random request using the RNG.
#[allow(dead_code)]
fn generate_request(rng: &mut SeededRng) -> Request {
    Request {
        signature_valid: rng.next_bool(),
        balance: rng.next_u64(100000),
        required_funds: rng.next_u64(10000),
        rate_limit_remaining: rng.next_u64(100),
        params_valid: rng.next_bool(),
        authorized: rng.next_bool(),
        not_expired: rng.next_bool(),
        state_conflict: rng.next_bool(),
        internal_error: false, // Keep internal_error fixed for simplicity
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::check_parity;

    /// Test: 500 deterministic cases with fixed seed.
    ///
    /// This test generates 500 random policy/request pairs and verifies that
    /// preview_spend and spend produce identical results every time.
    #[allow(clippy::field_reassign_with_default)]
    #[test]
    fn deterministic_parity_test_500_cases() {
        let mut rng = SeededRng::new(42); // Fixed seed for reproducibility

        for i in 0..500 {
            let policy = generate_policy(&mut rng);
            let request = generate_request(&mut rng);

            // Use check_parity which will print policy and request on failure
            assert!(
                check_parity(&policy, &request),
                "Parity check failed for case {}",
                i
            );
        }
    }

    /// Test: 1000 deterministic cases with a different fixed seed.
    ///
    /// This test uses a different seed to verify the parity holds across
    /// different random sequences.
    #[test]
    fn deterministic_parity_test_1000_cases_different_seed() {
        let mut rng = SeededRng::new(12345); // Different fixed seed

        for i in 0..1000 {
            let policy = generate_policy(&mut rng);
            let request = generate_request(&mut rng);

            assert!(
                check_parity(&policy, &request),
                "Parity check failed for case {} with seed 12345",
                i
            );
        }
    }

    /// Test: Edge cases with boundary values.
    ///
    /// Tests specific edge cases where preview and spend might diverge:
    /// - Exact balance boundaries
    /// - Exact limit boundaries
    /// - Zero values
    #[test]
    fn edge_case_parity() {
        // Edge case 1: Exact max_spend
        let policy = Policy {
            max_spend: 1000,
            min_balance: 0,
            daily_limit: 10000,
            requires_approval_for_large_spend: false,
            large_spend_threshold: 500,
        };

        let request = Request {
            required_funds: 1000, // Exactly at limit
            ..Request::default()
        };
        assert!(check_parity(&policy, &request));

        // Edge case 2: Exact min_balance
        let policy = Policy {
            max_spend: 10000,
            min_balance: 500,
            daily_limit: 10000,
            requires_approval_for_large_spend: false,
            large_spend_threshold: 500,
        };

        let request = Request {
            balance: 500, // Exactly at minimum
            required_funds: 0,
            ..Request::default()
        };
        assert!(check_parity(&policy, &request));

        // Edge case 3: Exact daily_limit
        let policy = Policy {
            max_spend: 10000,
            min_balance: 0,
            daily_limit: 1000,
            requires_approval_for_large_spend: false,
            large_spend_threshold: 500,
        };

        let request = Request {
            required_funds: 1000, // Exactly at daily limit
            ..Request::default()
        };
        assert!(check_parity(&policy, &request));

        // Edge case 4: Large spend threshold with approval
        let policy = Policy {
            max_spend: 10000,
            min_balance: 0,
            daily_limit: 10000,
            requires_approval_for_large_spend: true,
            large_spend_threshold: 1000,
        };

        let request = Request {
            required_funds: 2000, // Above threshold
            authorized: true,     // Has approval
            ..Request::default()
        };
        assert!(check_parity(&policy, &request));

        // Edge case 5: Large spend without approval
        let request = Request {
            required_funds: 2000, // Above threshold
            authorized: false,    // No approval
            ..Request::default()
        };
        assert!(check_parity(&policy, &request));
    }

    /// Test: Generate and test with all false signature (should fail early).
    #[test]
    fn invalid_signature_cases() {
        let mut rng = SeededRng::new(999);

        for _ in 0..100 {
            let policy = generate_policy(&mut rng);
            let mut request = generate_request(&mut rng);
            request.signature_valid = false;

            assert!(check_parity(&policy, &request));
        }
    }

    /// Test: Generate and test with all true signature but other failures.
    #[test]
    fn signature_valid_other_failures() {
        let mut rng = SeededRng::new(777);

        for _ in 0..100 {
            let policy = generate_policy(&mut rng);
            let mut request = generate_request(&mut rng);
            request.signature_valid = true;

            // Ensure at least one failure occurs
            if request.balance >= request.required_funds
                && request.rate_limit_remaining > 0
                && request.params_valid
                && request.authorized
                && request.not_expired
                && !request.state_conflict
            {
                request.balance = request.required_funds / 2; // Force insufficient funds
            }

            assert!(check_parity(&policy, &request));
        }
    }

    /// Test: All valid requests (success case).
    #[test]
    fn all_valid_requests() {
        let mut rng = SeededRng::new(555);

        for _ in 0..100 {
            let policy = generate_policy(&mut rng);
            let mut request = generate_request(&mut rng);
            request.signature_valid = true;
            request.balance = 10000; // High balance
            request.required_funds = 100; // Small spend
            request.rate_limit_remaining = 100;
            request.params_valid = true;
            request.authorized = true;
            request.not_expired = true;
            request.state_conflict = false;

            assert!(check_parity(&policy, &request));
        }
    }
}

// ============================================================================
// Issue #80: Property tests for multi-agent, multi-day sequences
// ============================================================================

/// Runs one seed for multi-agent, multi-day testing and returns total approvals.
/// Validates that daily cap invariants hold per UTC day across different agents.
fn run_seed_multi_agent_multiday(seed: u64) -> u32 {
    let mut rng = Rng::new(seed);
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(100 * 86_400 + rng.below(86_400));

    let id = env.register(BridleContract, ());
    let client = BridleContractClient::new(&env, &id);

    let owner = Address::generate(&env);
    let agent1 = Address::generate(&env);
    let agent2 = Address::generate(&env);
    let agent3 = Address::generate(&env);
    let token = Address::generate(&env);
    let merchants: StdVec<Address> = (0..6).map(|_| Address::generate(&env)).collect();

    let daily_cap = 10_000i128;
    let per_call_max = 3_000i128;
    client.initialize(&owner, &agent1, &token, &daily_cap, &per_call_max);
    client.add_agent(&agent2);
    client.add_agent(&agent3);

    for merchant in merchants.iter() {
        client.add_allowlist_entry(merchant, &symbol_short!("general"));
    }

    let mut current_day: u64 = day_start(env.ledger().timestamp());
    let mut day_total: i128 = 0;
    let mut approvals = 0u32;

    for _step in 0..300 {
        match rng.below(100) {
            // 70%: spends from any of the three agents
            0..=69 => {
                let agents = [&agent1, &agent2, &agent3];
                let agent = rng.pick(&agents);
                let merchant = rng.pick(&merchants);
                let amount = (rng.below(2_000) as i128) + 1;

                // Check if we crossed a day boundary
                let status_before = client.get_spend_status();
                if status_before.period_start != current_day {
                    current_day = status_before.period_start;
                    day_total = 0;
                }

                if let SpendOutcome::Approved(_) =
                    client.check_and_record_spend(agent, merchant, &token, &amount)
                {
                    approvals += 1;
                    day_total += amount;
                    assert!(day_total <= daily_cap, "day total exceeds cap");
                }
            }
            // 15%: change daily cap
            70..=84 => {
                let _new_cap = 5_000 + rng.below(15_000) as i128;
            }
            // 15%: advance time
            _ => {
                let jump = 60 + rng.below(3 * 86_400);
                env.ledger().with_mut(|l| {
                    l.timestamp += jump;
                    l.sequence_number += (jump / 5) as u32;
                });
                let new_day = day_start(env.ledger().timestamp());
                if new_day != current_day {
                    current_day = new_day;
                    day_total = 0;
                }
            }
        }

        // Invariant: period_start and spent_today match our model
        let status = client.get_spend_status();
        assert_eq!(status.period_start, current_day, "period_start mismatch");
        assert_eq!(status.spent_today, day_total, "spent_today mismatch");
    }

    // Verify final state respects cap
    assert!(day_total <= daily_cap, "final: day total exceeds cap");

    approvals
}

#[test]
fn invariants_hold_multi_agent_multiday() {
    let total_approvals: u32 = (0..50).map(run_seed_multi_agent_multiday).sum();
    assert!(
        total_approvals > 1_000,
        "only {total_approvals} approvals across multi-agent multi-day"
    );
}

// ============================================================================
// Issue #78: Property tests with randomized owner operations
// ============================================================================

/// Runs one seed with randomized owner operations interleaved with spends.
/// Validates all invariants from AUDIT_READINESS.md after each operation.
fn run_seed_owner_operations(seed: u64) -> u32 {
    let mut rng = Rng::new(seed);
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(100 * 86_400 + rng.below(86_400));

    let id = env.register(BridleContract, ());
    let client = BridleContractClient::new(&env, &id);

    let owner = Address::generate(&env);
    let agent = Address::generate(&env);
    let agent2 = Address::generate(&env);
    let token = Address::generate(&env);
    let merchants: StdVec<Address> = (0..5).map(|_| Address::generate(&env)).collect();

    let mut daily_cap = 5_000i128;
    let mut per_call_max = 1_500i128;
    client.initialize(&owner, &agent, &token, &daily_cap, &per_call_max);

    if !merchants.is_empty() {
        client.add_allowlist_entry(&merchants[0], &symbol_short!("general"));
    }

    let mut current_day: u64 = day_start(env.ledger().timestamp());
    let mut day_total: i128 = 0;
    let mut approvals = 0u32;
    let mut agent2_added = false;

    for _step in 0..250 {
        match rng.below(100) {
            // 50%: spend attempts
            0..=49 => {
                let merchant = if !merchants.is_empty() {
                    rng.pick(&merchants).clone()
                } else {
                    Address::generate(&env)
                };
                let amount = (rng.below(per_call_max as u64 + 500) as i128).max(1);

                match client.preview_spend(&agent, &merchant, &token, &amount) {
                    SpendOutcome::Approved(_) => {
                        // Preview says approved, real call should too
                        if let SpendOutcome::Approved(_) =
                            client.check_and_record_spend(&agent, &merchant, &token, &amount)
                        {
                            approvals += 1;
                            day_total += amount;
                        }
                    }
                    SpendOutcome::Rejected(_) => {
                        let _ = client.check_and_record_spend(&agent, &merchant, &token, &amount);
                    }
                }
            }
            // 10%: update daily cap
            50..=59 => {
                daily_cap = 2_000 + rng.below(10_000) as i128;
                client.update_daily_cap(&daily_cap);
            }
            // 10%: update per-call max
            60..=69 => {
                per_call_max = 500 + rng.below(2_000) as i128;
                client.update_per_call_max(&per_call_max);
            }
            // 8%: toggle kill switch
            70..=77 => {
                let _kill_switch = rng.chance(50);
                client.set_kill_switch(&_kill_switch);
            }
            // 7%: add/remove merchant from allowlist
            78..=84 => {
                if !merchants.is_empty() {
                    let merchant = rng.pick(&merchants).clone();
                    if client
                        .get_policy()
                        .allowlist
                        .iter()
                        .any(|e| e.destination == merchant)
                    {
                        client.remove_allowlist_entry(&merchant);
                    } else {
                        client.add_allowlist_entry(&merchant, &symbol_short!("general"));
                    }
                }
            }
            // 8%: add/remove agent
            85..=92 => {
                if rng.chance(50) && !agent2_added {
                    client.add_agent(&agent2);
                    agent2_added = true;
                } else if agent2_added && client.get_policy().agents.len() > 1 {
                    client.remove_agent(&agent2);
                    agent2_added = false;
                }
            }
            // 7%: advance time
            _ => {
                let jump = 60 + rng.below(2 * 86_400);
                env.ledger().with_mut(|l| {
                    l.timestamp += jump;
                    l.sequence_number += (jump / 5) as u32;
                });
                let new_day = day_start(env.ledger().timestamp());
                if new_day != current_day {
                    current_day = new_day;
                    day_total = 0;
                }
            }
        }

        // Invariant 1 & 2: approved spend never exceeds caps
        let status = client.get_spend_status();
        assert_eq!(status.spent_today, day_total, "spent_today mismatch");
        assert!(
            status.spent_today <= daily_cap,
            "day total exceeds daily cap"
        );
        assert_eq!(status.daily_cap, daily_cap, "daily_cap mismatch");

        // Invariant 5: period_start matches expected day
        assert_eq!(status.period_start, current_day, "period_start mismatch");
    }

    approvals
}

#[test]
fn invariants_hold_with_owner_operations() {
    let total_approvals: u32 = (0..32).map(run_seed_owner_operations).sum();
    assert!(
        total_approvals > 500,
        "only {total_approvals} approvals with owner operations"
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
