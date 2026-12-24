# Audit Readiness

This document identifies 10 specific questions about the contract's risk areas that auditors should review.

---

## Questions for Auditors

### 1. RejectReason Precedence Order (src/lib.rs:17-29)

**Question:** Is the current `RejectReason` enum ordering appropriate for security-sensitive dashboards that rely on this order?

**Context:** The order is documented in `docs/INTERFACE.md` and enforced in `validate_request()`. The `InvalidSignature` check always runs first. Could this ordering introduce security blind spots if an attacker knows which check will be returned when multiple rules fail simultaneously?

**Code:** `RejectReason` enum (lines 17-29), `validate_request()` (lines 66-106)

---

### 2. Balance Check Semantics (src/lib.rs:85-87)

**Question:** Should `balance < required_funds` return `InsufficientFunds` or should it be `balance <= required_funds` to prevent draining an account to exactly zero?

**Context:** The current check `request.balance < request.required_funds` allows spending if `balance == required_funds`. This could result in the account balance dropping to zero, which may have different security implications than having a positive remaining balance.

**Code:** `validate_request()` line 85, `find_all_failures()` line 146

---

### 3. Rate Limit Check Edge Case (src/lib.rs:90-92)

**Question:** Is `rate_limit_remaining == 0` the correct condition, or should it be `rate_limit_remaining < required_funds` to prevent exceeding remaining capacity?

**Context:** The current check only prevents spending when the rate limit counter is exactly zero. A more robust check might verify that `rate_limit_remaining >= required_funds` to ensure the transaction can actually be completed within the rate limit.

**Code:** `validate_request()` line 90, `find_all_failures()` line 150

---

### 4. Missing Signed Message Hash Validation (src/lib.rs:51-53)

**Question:** The `signature_valid` field is a boolean - how is this populated and can it be forged or manipulated before reaching this validation?

**Context:** In a real system, signature validation would involve cryptographic verification of a message hash. The current implementation treats this as a trustable boolean. If this field can be set to `true` by an attacker, all subsequent checks are bypassed.

**Code:** `Request` struct line 51, `validate_request()` lines 69-71

---

### 5. Preview/Spend Parity Guarantee (src/lib.rs:206-247)

**Question:** Are `preview_spend()` and `spend()` guaranteed to remain identical in all future code changes? What mechanism enforces this parity?

**Context:** Both functions contain identical logic, but there's no compile-time guarantee they stay in sync. If they diverge, callers relying on `preview_spend()` for simulation could make incorrect decisions.

**Code:** `preview_spend()` (lines 206-224), `spend()` (lines 233-251), `check_parity()` (lines 255-271)

---

### 6. Policy min_balance Enforcement Timing (src/lib.rs:216-218)

**Question:** Should `min_balance` be checked before or after the `required_funds` deduction? Current implementation checks `request.balance < policy.min_balance`.

**Context:** The policy checks happen *before* any funds are deducted from the request. If this is a simulation, this may be correct. But if `min_balance` represents a reserve that must remain *after* a transaction completes, the check should be `request.balance - required_funds >= policy.min_balance`.

**Code:** `preview_spend()` lines 216-218, `spend()` lines 240-242

---

### 7. Daily Limit Bypass via Multiple Small Transactions (src/lib.rs:220-222)

**Question:** Can an attacker bypass `daily_limit` by making many transactions just under the limit?

**Context:** The current check `request.required_funds > policy.daily_limit` only validates a single transaction against the daily cap. There's no state tracking of cumulative daily spending, so repeated transactions of `daily_limit - 1` would each pass individually.

**Code:** `preview_spend()` lines 220-222, `spend()` lines 244-246

---

### 8. Authorization Check Logic (src/lib.rs:224-229)

**Question:** Does `requires_approval_for_large_spend && required_funds > large_spend_threshold && !authorized` correctly handle all authorization scenarios?

**Context:** The condition requires *all three* to be true. But what if `requires_approval_for_large_spend` is true and `required_funds > large_spend_threshold` are true, but the caller *is* authorized? The transaction passes. Is this intentional? Should there be an explicit `is_approval_required && !is_approved` check that fails?

**Code:** `preview_spend()` lines 224-229, `spend()` lines 248-253

---

### 9. State Conflict Detection Mechanism (src/lib.rs:96-98)

**Question:** How is `state_conflict` determined? Can it be set to `true` by an attacker to cause a denial of service?

**Context:** If `state_conflict` can be set arbitrarily by external input, an attacker could cause legitimate transactions to fail by forcing the conflict flag. This should be determined solely by internal state, not user-controlled input.

**Code:** `Request` struct line 59, `validate_request()` lines 96-98

---

### 10. Missing Reentrancy Protection (src/lib.rs:51-61)

**Question:** Are there any external calls made after validation that could trigger reentrancy attacks?

**Context:** The current code is validation-only, but if `spend()` were extended to make external calls (e.g., transferring tokens), there's no reentrancy guard. The contract follows the "check-then-act" pattern, but if external calls are added later, `nonReentrant` or similar guards may be needed.

**Code:** `spend()` function lines 233-251

---

## Summary

- **High Priority (security-critical):** Questions 4, 10
- **Medium Priority (business logic):** Questions 1, 2, 3, 6, 7, 8
- **Low Priority (edge cases):** Questions 5, 9

Reviewers should verify each answer and document any code changes made to address these concerns.
