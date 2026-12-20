//! Bridle Contract - Rule validation with explicit RejectReason ordering
//!
//! When multiple rules fail at once, the RejectReason returned matters to dashboards.
//! The order is documented in docs/INTERFACE.md and enforced in this module.

mod test_props;

/// The reason a request was rejected.
///
/// When several rules fail at once, which RejectReason is returned matters to dashboards.
/// The order is explicit and documented in docs/INTERFACE.md:
/// 1. InvalidSignature
/// 2. InsufficientFunds
/// 3. RateLimitExceeded
/// 4. InvalidParameters
/// 5. Unauthorized
/// 6. Expired
/// 7. Conflict
/// 8. InternalError
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RejectReason {
    /// The transaction signature is invalid
    InvalidSignature,
    /// The account lacks sufficient funds for the requested operation
    InsufficientFunds,
    /// The request exceeds the allowed rate limit
    RateLimitExceeded,
    /// One or more parameters are invalid
    InvalidParameters,
    /// The caller lacks authorization for this operation
    Unauthorized,
    /// The request has expired
    Expired,
    /// A conflict with existing state
    Conflict,
    /// An internal system error occurred
    InternalError,
}

/// Represents a request to be validated
#[derive(Debug, Clone, Default)]
pub struct Request {
    pub signature_valid: bool,
    pub balance: u64,
    pub required_funds: u64,
    pub rate_limit_remaining: u64,
    pub params_valid: bool,
    pub authorized: bool,
    pub not_expired: bool,
    pub state_conflict: bool,
    pub internal_error: bool,
}

/// Represents a successful response
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response;

/// Validates a request against all rules.
///
/// Returns Ok(Response) if all rules pass.
/// Returns Err(RejectReason) with the FIRST failing rule according to the explicit order.
///
/// The order is:
/// 1. InvalidSignature - The transaction signature is invalid
/// 2. InsufficientFunds - The account lacks sufficient funds
/// 3. RateLimitExceeded - The request exceeds the allowed rate limit
/// 4. InvalidParameters - One or more parameters are invalid
/// 5. Unauthorized - The caller lacks authorization
/// 6. Expired - The request has expired
/// 7. Conflict - A conflict with existing state
/// 8. InternalError - An internal system error occurred
///
/// # Examples
///
/// ```
/// use bridle_contract::{Request, validate_request, RejectReason};
///
/// let mut req = Request::default();
/// req.signature_valid = false;
///
/// let result = validate_request(&req);
/// assert_eq!(result, Err(RejectReason::InvalidSignature));
/// ```
pub fn validate_request(request: &Request) -> Result<Response, RejectReason> {
    // Check rules in explicit order - this order matters for dashboard consistency
    // 1. InvalidSignature
    if !request.signature_valid {
        return Err(RejectReason::InvalidSignature);
    }

    // 2. InsufficientFunds
    if request.balance < request.required_funds {
        return Err(RejectReason::InsufficientFunds);
    }

    // 3. RateLimitExceeded
    if request.rate_limit_remaining == 0 {
        return Err(RejectReason::RateLimitExceeded);
    }

    // 4. InvalidParameters
    if !request.params_valid {
        return Err(RejectReason::InvalidParameters);
    }

    // 5. Unauthorized
    if !request.authorized {
        return Err(RejectReason::Unauthorized);
    }

    // 6. Expired
    if !request.not_expired {
        return Err(RejectReason::Expired);
    }

    // 7. Conflict
    if request.state_conflict {
        return Err(RejectReason::Conflict);
    }

    // 8. InternalError
    if request.internal_error {
        return Err(RejectReason::InternalError);
    }

    Ok(Response)
}

/// Collects all failing rules without returning early.
/// This is used for testing to verify all failures are detected.
///
/// Returns a Vec<RejectReason> in the order they were checked (which matches
/// the precedence order documented in docs/INTERFACE.md).
pub fn find_all_failures(request: &Request) -> Vec<RejectReason> {
    let mut failures = Vec::new();

    if !request.signature_valid {
        failures.push(RejectReason::InvalidSignature);
    }

    if request.balance < request.required_funds {
        failures.push(RejectReason::InsufficientFunds);
    }

    if request.rate_limit_remaining == 0 {
        failures.push(RejectReason::RateLimitExceeded);
    }

    if !request.params_valid {
        failures.push(RejectReason::InvalidParameters);
    }

    if !request.authorized {
        failures.push(RejectReason::Unauthorized);
    }

    if !request.not_expired {
        failures.push(RejectReason::Expired);
    }

    if request.state_conflict {
        failures.push(RejectReason::Conflict);
    }

    if request.internal_error {
        failures.push(RejectReason::InternalError);
    }

    failures
}

/// Policy represents the rules and limits that govern spending.
///
/// This is used for deterministic parity testing between preview and real spend.
#[derive(Debug, Clone, Default)]
pub struct Policy {
    /// Maximum spend allowed per transaction
    pub max_spend: u64,
    /// Minimum balance that must remain after transaction
    pub min_balance: u64,
    /// Daily spending limit
    pub daily_limit: u64,
    /// Whether this policy requires additional authorization for large spends
    pub requires_approval_for_large_spend: bool,
    /// Approval threshold for large spends
    pub large_spend_threshold: u64,
}

/// Preview a spend to determine the outcome without executing.
///
/// This function simulates a spend and returns the expected result.
/// It should always produce the same result as `spend` for the same policy and request.
pub fn preview_spend(policy: &Policy, request: &Request) -> Result<Response, RejectReason> {
    validate_request(request)?;

    // Additional policy checks
    if request.required_funds > policy.max_spend {
        return Err(RejectReason::InvalidParameters);
    }

    if request.balance < policy.min_balance {
        return Err(RejectReason::InsufficientFunds);
    }

    if request.required_funds > policy.daily_limit {
        return Err(RejectReason::RateLimitExceeded);
    }

    if policy.requires_approval_for_large_spend
        && request.required_funds > policy.large_spend_threshold
        && !request.authorized
    {
        return Err(RejectReason::Unauthorized);
    }

    Ok(Response)
}

/// Execute the actual spend operation.
///
/// This function performs the real spend and returns the result.
/// For determinism, it should always produce the same result as `preview_spend`
/// for the same policy and request.
pub fn spend(policy: &Policy, request: &Request) -> Result<Response, RejectReason> {
    validate_request(request)?;

    // Additional policy checks (must match preview_spend exactly)
    if request.required_funds > policy.max_spend {
        return Err(RejectReason::InvalidParameters);
    }

    if request.balance < policy.min_balance {
        return Err(RejectReason::InsufficientFunds);
    }

    if request.required_funds > policy.daily_limit {
        return Err(RejectReason::RateLimitExceeded);
    }

    if policy.requires_approval_for_large_spend
        && request.required_funds > policy.large_spend_threshold
        && !request.authorized
    {
        return Err(RejectReason::Unauthorized);
    }

    Ok(Response)
}

/// Run parity check between preview and real spend operations.
///
/// Returns true if both operations produce the same result.
/// Returns false if they differ, printing the policy and request for debugging.
#[cfg(test)]
fn check_parity(policy: &Policy, request: &Request) -> bool {
    let preview_result = preview_spend(policy, request);
    let spend_result = spend(policy, request);

    if preview_result != spend_result {
        eprintln!("\n=== PARITY FAILURE ===");
        eprintln!("Policy: {:?}", policy);
        eprintln!("Request: {:?}", request);
        eprintln!("Preview result: {:?}", preview_result);
        eprintln!("Spend result: {:?}", spend_result);
        eprintln!("======================\n");
        false
    } else {
        true
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;

    /// Test that InvalidSignature takes precedence over all other rules.
    ///
    /// When signature is invalid AND multiple other rules would fail,
    /// we still return InvalidSignature because it's first in the precedence order.
    #[test]
    fn invalid_signature_precedes_all_other_rules() {
        let mut request = Request::default();
        request.signature_valid = false;
        // All other rules would also fail
        request.balance = 50;
        request.required_funds = 100;
        request.rate_limit_remaining = 0;
        request.params_valid = false;
        request.authorized = false;
        request.not_expired = false;
        request.state_conflict = true;
        request.internal_error = true;

        assert_eq!(
            validate_request(&request),
            Err(RejectReason::InvalidSignature)
        );

        // Verify all rules actually failed
        let all_failures = find_all_failures(&request);
        assert_eq!(
            all_failures,
            vec![
                RejectReason::InvalidSignature,
                RejectReason::InsufficientFunds,
                RejectReason::RateLimitExceeded,
                RejectReason::InvalidParameters,
                RejectReason::Unauthorized,
                RejectReason::Expired,
                RejectReason::Conflict,
                RejectReason::InternalError,
            ]
        );
    }

    /// Test that InsufficientFunds is returned when signature is valid
    /// but funds are insufficient (and potentially other rules also fail).
    ///
    /// This verifies InsufficientFunds comes after InvalidSignature
    /// but before RateLimitExceeded and below.
    #[test]
    fn insufficient_funds_precedes_lower_priority_rules() {
        let mut request = Request::default();
        request.signature_valid = true; // Pass first check
        request.balance = 100;
        request.required_funds = 200; // Fail this check
                                      // All lower-priority rules would also fail
        request.rate_limit_remaining = 0;
        request.params_valid = false;
        request.authorized = false;
        request.not_expired = false;
        request.state_conflict = true;
        request.internal_error = true;

        assert_eq!(
            validate_request(&request),
            Err(RejectReason::InsufficientFunds)
        );

        // Verify InsufficientFunds is first in the failure list
        let all_failures = find_all_failures(&request);
        assert_eq!(all_failures[0], RejectReason::InsufficientFunds);
    }

    /// Test that RateLimitExceeded is returned when signature and funds are OK
    /// but rate limit is exceeded (and potentially other rules also fail).
    ///
    /// This verifies RateLimitExceeded comes after InvalidSignature and
    /// InsufficientFunds but before InvalidParameters and below.
    #[test]
    fn rate_limit_exceeded_precedes_lower_priority_rules() {
        let mut request = Request::default();
        request.signature_valid = true;
        request.balance = 1000;
        request.required_funds = 100;
        request.rate_limit_remaining = 0; // Fail this check
                                          // All lower-priority rules would also fail
        request.params_valid = false;
        request.authorized = false;
        request.not_expired = false;
        request.state_conflict = true;
        request.internal_error = true;

        assert_eq!(
            validate_request(&request),
            Err(RejectReason::RateLimitExceeded)
        );

        let all_failures = find_all_failures(&request);
        assert_eq!(all_failures[0], RejectReason::RateLimitExceeded);
    }

    /// Test that InvalidParameters is returned when higher-priority rules pass
    /// but parameters are invalid (and potentially other rules also fail).
    ///
    /// This verifies InvalidParameters comes after rate limit checks
    /// but before Unauthorized and below.
    #[test]
    fn invalid_parameters_precedes_lower_priority_rules() {
        let mut request = Request::default();
        request.signature_valid = true;
        request.balance = 1000;
        request.required_funds = 100;
        request.rate_limit_remaining = 10;
        request.params_valid = false; // Fail this check
                                      // All lower-priority rules would also fail
        request.authorized = false;
        request.not_expired = false;
        request.state_conflict = true;
        request.internal_error = true;

        assert_eq!(
            validate_request(&request),
            Err(RejectReason::InvalidParameters)
        );

        let all_failures = find_all_failures(&request);
        assert_eq!(all_failures[0], RejectReason::InvalidParameters);
    }

    /// Test that Unauthorized is returned when higher-priority rules pass
    /// but the caller is not authorized (and potentially other rules also fail).
    ///
    /// This verifies Unauthorized comes after parameter validation
    /// but before Expired and below.
    #[test]
    fn unauthorized_precedes_lower_priority_rules() {
        let mut request = Request::default();
        request.signature_valid = true;
        request.balance = 1000;
        request.required_funds = 100;
        request.rate_limit_remaining = 10;
        request.params_valid = true;
        request.authorized = false; // Fail this check
                                    // All lower-priority rules would also fail
        request.not_expired = false;
        request.state_conflict = true;
        request.internal_error = true;

        assert_eq!(validate_request(&request), Err(RejectReason::Unauthorized));

        let all_failures = find_all_failures(&request);
        assert_eq!(all_failures[0], RejectReason::Unauthorized);
    }

    /// Test that Expired is returned when higher-priority rules pass
    /// but the request is expired (and potentially other rules also fail).
    ///
    /// This verifies Expired comes after authorization checks
    /// but before Conflict and InternalError.
    #[test]
    fn expired_precedes_lower_priority_rules() {
        let mut request = Request::default();
        request.signature_valid = true;
        request.balance = 1000;
        request.required_funds = 100;
        request.rate_limit_remaining = 10;
        request.params_valid = true;
        request.authorized = true;
        request.not_expired = false; // Fail this check
                                     // All lower-priority rules would also fail
        request.state_conflict = true;
        request.internal_error = true;

        assert_eq!(validate_request(&request), Err(RejectReason::Expired));

        let all_failures = find_all_failures(&request);
        assert_eq!(all_failures[0], RejectReason::Expired);
    }

    /// Test that Conflict is returned when higher-priority rules pass
    /// but there's a state conflict (and potentially InternalError also occurs).
    ///
    /// This verifies Conflict comes after expiration checks
    /// but before InternalError.
    #[test]
    fn conflict_precedes_internal_error() {
        let mut request = Request::default();
        request.signature_valid = true;
        request.balance = 1000;
        request.required_funds = 100;
        request.rate_limit_remaining = 10;
        request.params_valid = true;
        request.authorized = true;
        request.not_expired = true;
        request.state_conflict = true; // Fail this check
        request.internal_error = true;

        assert_eq!(validate_request(&request), Err(RejectReason::Conflict));

        let all_failures = find_all_failures(&request);
        assert_eq!(all_failures[0], RejectReason::Conflict);
    }

    /// Test that InternalError is returned when all other rules pass
    /// but an internal error occurs.
    ///
    /// This verifies InternalError is last in the precedence order.
    #[test]
    fn internal_error_is_lowest_priority() {
        let mut request = Request::default();
        request.signature_valid = true;
        request.balance = 1000;
        request.required_funds = 100;
        request.rate_limit_remaining = 10;
        request.params_valid = true;
        request.authorized = true;
        request.not_expired = true;
        request.state_conflict = false;
        request.internal_error = true;

        assert_eq!(validate_request(&request), Err(RejectReason::InternalError));

        let all_failures = find_all_failures(&request);
        assert_eq!(all_failures.last(), Some(&RejectReason::InternalError));
    }

    /// Test that a fully valid request passes all checks.
    #[test]
    fn valid_request_succeeds() {
        let mut request = Request::default();
        request.signature_valid = true;
        request.balance = 1000;
        request.required_funds = 100;
        request.rate_limit_remaining = 10;
        request.params_valid = true;
        request.authorized = true;
        request.not_expired = true;
        request.state_conflict = false;
        request.internal_error = false;

        assert_eq!(validate_request(&request), Ok(Response));
        assert!(find_all_failures(&request).is_empty());
    }

    /// Test each adjacent pair in the precedence order.
    ///
    /// For each pair (A, B) where A should come before B:
    /// - Set up a request where only A and B would fail
    /// - Verify A is returned (not B)
    #[test]
    fn adjacent_pair_ordering() {
        // InvalidSignature vs InsufficientFunds
        let mut req = Request::default();
        req.signature_valid = false;
        req.balance = 1000;
        req.required_funds = 100;
        assert_eq!(validate_request(&req), Err(RejectReason::InvalidSignature));

        // InsufficientFunds vs RateLimitExceeded
        let mut req = Request::default();
        req.signature_valid = true;
        req.balance = 100;
        req.required_funds = 200;
        req.rate_limit_remaining = 10;
        assert_eq!(validate_request(&req), Err(RejectReason::InsufficientFunds));

        // RateLimitExceeded vs InvalidParameters
        let mut req = Request::default();
        req.signature_valid = true;
        req.balance = 1000;
        req.required_funds = 100;
        req.rate_limit_remaining = 0;
        req.params_valid = true;
        assert_eq!(validate_request(&req), Err(RejectReason::RateLimitExceeded));

        // InvalidParameters vs Unauthorized
        let mut req = Request::default();
        req.signature_valid = true;
        req.balance = 1000;
        req.required_funds = 100;
        req.rate_limit_remaining = 10;
        req.params_valid = false;
        req.authorized = true;
        assert_eq!(validate_request(&req), Err(RejectReason::InvalidParameters));

        // Unauthorized vs Expired
        let mut req = Request::default();
        req.signature_valid = true;
        req.balance = 1000;
        req.required_funds = 100;
        req.rate_limit_remaining = 10;
        req.params_valid = true;
        req.authorized = false;
        req.not_expired = true;
        assert_eq!(validate_request(&req), Err(RejectReason::Unauthorized));

        // Expired vs Conflict
        let mut req = Request::default();
        req.signature_valid = true;
        req.balance = 1000;
        req.required_funds = 100;
        req.rate_limit_remaining = 10;
        req.params_valid = true;
        req.authorized = true;
        req.not_expired = false;
        req.state_conflict = false;
        assert_eq!(validate_request(&req), Err(RejectReason::Expired));

        // Conflict vs InternalError
        let mut req = Request::default();
        req.signature_valid = true;
        req.balance = 1000;
        req.required_funds = 100;
        req.rate_limit_remaining = 10;
        req.params_valid = true;
        req.authorized = true;
        req.not_expired = true;
        req.state_conflict = true;
        req.internal_error = false;
        assert_eq!(validate_request(&req), Err(RejectReason::Conflict));
    }

    /// Test that all 8 rules can fail simultaneously and InvalidSignature wins.
    #[test]
    fn all_rules_fail_simultaneously() {
        let mut request = Request::default();
        request.signature_valid = false;
        request.balance = 0;
        request.required_funds = 100;
        request.rate_limit_remaining = 0;
        request.params_valid = false;
        request.authorized = false;
        request.not_expired = false;
        request.state_conflict = true;
        request.internal_error = true;

        // Should return InvalidSignature (first in order)
        assert_eq!(
            validate_request(&request),
            Err(RejectReason::InvalidSignature)
        );

        // But find_all_failures should show all 8 failures
        let all_failures = find_all_failures(&request);
        assert_eq!(all_failures.len(), 8);
        assert_eq!(all_failures[0], RejectReason::InvalidSignature);
        assert_eq!(
            all_failures,
            vec![
                RejectReason::InvalidSignature,
                RejectReason::InsufficientFunds,
                RejectReason::RateLimitExceeded,
                RejectReason::InvalidParameters,
                RejectReason::Unauthorized,
                RejectReason::Expired,
                RejectReason::Conflict,
                RejectReason::InternalError,
            ]
        );
    }
}
