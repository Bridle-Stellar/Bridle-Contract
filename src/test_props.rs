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
