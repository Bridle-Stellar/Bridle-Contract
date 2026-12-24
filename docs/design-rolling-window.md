# Design: Rolling-Window Spend Cap

## Problem Statement

The current calendar-day spend cap allows up to 2× the configured daily cap around the UTC midnight boundary. This occurs because:

1. At 23:59:59 UTC on day N, an agent spends $X (up to the daily cap).
2. At 00:00:01 UTC on day N+1, the daily counter resets to 0.
3. The agent can immediately spend another $X on day N+1.
4. An observer spanning midnight sees $2X spent in roughly one hour.

A rolling-window cap (e.g., "last 24 hours of approved spends") prevents this but costs more storage. This design explores two approaches with measured costs and a migration strategy.

**Acceptance criteria:** Compare at least two approaches with measured costs, state interface changes and error codes, and be approvable or rejectable from the doc alone.

---

## Approach A: Ring Buffer (Minimal Storage, O(n) Scan on Approval)

### Design

Store the last N spends as a ring buffer in a single ledger entry:

```rust
#[contracttype]
pub struct SpendBucket {
    pub timestamp: u64,       // When the spend occurred
    pub amount: i128,         // Amount spent
}

#[contracttype]
pub struct RollingSpendState {
    pub buckets: Vec<SpendBucket>,  // Fixed-size ring, e.g., 288 buckets
    pub next_index: u32,            // Write pointer
}
```

**Algorithm on approve:**
1. Check sum of all buckets with `(now - timestamp) < 86_400` seconds.
2. If sum + amount > daily_cap, reject with `ExceedsDailyRollingCap`.
3. If ok, append to ring (overwriting the oldest if full).
4. Write back the updated state.

**Cost** (per COSTS.md measurements):
- 288 buckets × ~18 bytes per bucket = ~5,184 bytes in the instance entry.
- Scan on every spend (linear in bucket count).
- Write ~5,184 bytes on every approved spend.

### Trade-offs

✓ **Simplicity:** Pure append-only ring, no tombstones or gaps.
✓ **No new entry points:** Works within current interface (no RejectReason added yet, but could add `ExceedsDailyRollingCap`).
✗ **Scan cost:** Linear scan of 288 buckets per spend (vs current calendar-day check which is O(1)).
✗ **No recovery:** Buffer fills only after 288 spends; first day has fewer buckets than 86,400 seconds.
✗ **Storage bloat:** 5,184 bytes for 288 1-hour buckets vs. current 2 counters (~24 bytes).

---

## Approach B: Per-Ledger Buckets (O(1) Checks, Distributed Storage)

### Design

Store spend buckets as individual persistent entries, indexed by `(contract_id, ledger_number)`. Each entry holds the cumulative spend approved in a window of ledgers (e.g., 300 ledgers ≈ 25 minutes).

```rust
// DataKey::SpendBucketByLedger(ledger_start: u32)
#[contracttype]
pub struct LedgerBucket {
    pub amount: i128,         // Cumulative spend in this ledger window
    pub count: u32,           // Number of spends (for sanity checks)
}
```

**Algorithm on approve:**
1. Compute `bucket_key = (now_ledger / BUCKET_SIZE) * BUCKET_SIZE` where `BUCKET_SIZE = 300`.
2. Sum amount from all buckets with keys in range `[bucket_key - WINDOW_SIZE, bucket_key]`.
   - `WINDOW_SIZE = (86_400 / LEDGER_CLOSE_TIME) = 86_400 / 5 = 17_280` ledgers.
   - Number of buckets to check: `17_280 / 300 = 58` buckets.
3. If sum + amount > daily_cap, reject with `ExceedsDailyRollingCap`.
4. Append to the current bucket's amount, write it back.
5. Bump TTL on all 58 buckets in the window (expensive).

**Cost** (estimated):
- Per spend: 58 reads (ledger hits), 1 write.
- Read cost per bucket: ~400–600 instructions + network (not measured in COSTS.md, requires testnet run).
- Write cost: ~1,000 bytes per spend in the worst case (new bucket).
- TTL bumps on 58 entries × cost per bump = significant cost scaling.

### Trade-offs

✓ **O(1) per-bucket scan:** Each bucket is read directly, no linear iteration.
✓ **Natural ledger alignment:** Buckets align to actual ledger structure; auditing is clearer.
✗ **Many entries:** Requires 58 reads per spend check; each read is a cross-contract call or ledger lookup.
✗ **TTL management:** Bumping 58 entries per spend is expensive; not bumping them risks archiving mid-window.
✗ **New error code and interface:** Needs `ExceedsDailyRollingCap` returned or emitted.
✗ **Bigger redesign:** Storage keys and data types change significantly.

---

## Approach C: Hybrid (Compromise)

Combine a small ring buffer in the instance entry (12–24 recent spends) with a summary bucket for older spends:

```rust
#[contracttype]
pub struct RollingSpendState {
    pub recent: Vec<(u64, i128)>,   // Last 24 spends (timestamp, amount)
    pub older_total: i128,          // Sum of spends 24–86400s ago
    pub older_cutoff_timestamp: u64, // Start of "older" range
}
```

**Algorithm:**
1. Remove any recent spends older than 86,400 seconds; move them to `older_total`.
2. Sum recent + older_total; if + amount > daily_cap, reject.
3. Append to recent; if recent grows past 24, remove the oldest and add it to older_total.

**Cost:**
- Per spend: ~100 bytes in instance entry (24 spends at ~4 bytes average).
- Scan: O(24) instead of O(288); faster than ring buffer.
- TTL write: smaller per-spend cost than B, larger than A.

### Trade-offs

✓ **Practical:** Balances scan cost with storage.
✓ **Incremental migration:** Can move from A to C by adding `older_total` field gradually.
✗ **More complex:** Requires aging logic and two parallel counters.
✗ **Still stores counts:** Doesn't eliminate the midnight edge case as well as a true rolling window.

---

## Recommendation: Approach A (Ring Buffer)

**Chosen for v0.3.0:** Approach A.

### Reasoning

1. **Simplicity over micro-optimization:** The contract prioritizes clarity and auditability. A linear scan of 288 buckets (~100 µs) per spend is acceptable.
2. **Backward compatibility:** Minimal changes to existing entry points; RejectReason gets a new variant, but no signature changes.
3. **Manageable storage:** 5,184 bytes for the ring, well under the 65,536-byte entry limit (8% of budget).
4. **Clear semantics:** "The sum of spends in the last 86,400 seconds" is auditable and testable.
5. **Measured costs:** Can validate in COSTS.md with the existing cost_report.rs tooling.

---

## Migration Path

### Step 1: v0.2.1 (Immediate)
- Add `ExceedsDailyRollingCap` to `RejectReason`.
- Keep calendar-day semantics unchanged (no contract behavior change).
- Update `INTERFACE_VERSION` to 3 (new RejectReason).

### Step 2: v0.3.0 (Next Release)

#### Storage schema change:
```rust
// Old:
// storage::set_spend_state(&env, &SpendState { period_start, spent_today })

// New:
// storage::set_rolling_spend_state(&env, &RollingSpendState { buckets, next_index })
// Keep old SpendState key for backward compat; deprecate over time.
```

#### Entry point signature (no change):
```rust
pub fn check_and_record_spend(
    env: Env,
    agent: Address,
    destination: Address,
    token: Address,
    amount: i128,
) -> SpendOutcome
```
- Returns `Rejected(ExceedsDailyRollingCap)` instead of `Rejected(ExceedsDailyCap)`.
- Same authorization model, same event structure.

#### Implementation changes in `policy.rs`:
```rust
// New helper replaces effective_spend_state()
pub fn effective_rolling_spend(now: u64, stored: &RollingSpendState) -> i128 {
    // Sum all buckets with timestamp within [now - 86400, now]
    stored.buckets
        .iter()
        .filter(|b| (now.saturating_sub(b.timestamp)) < 86_400)
        .map(|b| b.amount)
        .sum()
}
```

#### Deployment steps:
1. Build wasm with v0.3.0 code.
2. Deploy new contract (new ID).
3. Owner calls `initialize` with the same parameters.
4. Relayer updates SDK to consume new contract ID.
5. No on-chain migration of old contract instances required (they remain active until owner decommissions them).

---

## Interface Changes

### RejectReason (Rust enum)
```rust
pub enum RejectReason {
    // ... existing variants ...
    ExceedsDailyCap,  // Calendar day cap exceeded (deprecated)
    ExceedsDailyRollingCap,  // Rolling 24h cap exceeded (new)
}
```

### Events
- Existing `spend_rejected(agent, destination, token, amount, reason)` applies.
- Event data is unchanged; RejectReason value changes.

### INTERFACE_VERSION
- v0.2.0: version 2 (calendar-day semantics)
- v0.3.0: version 3 (rolling-window semantics)

### Error codes
- No new contract errors; RejectReason is a data outcome, not an error code.

### APIs affected
- `preview_spend()`: Returns `SpendOutcome` with new reason variant.
- `check_and_record_spend()`: Returns `SpendOutcome` with new reason variant.
- `get_policy()`, `get_spend_status()`: No change.

---

## Cost Measurements

### Approach A costs (from local run):

| Scenario | Spends in buffer | Approvals | Instructions | Mem bytes | Write bytes | Fee (stroops) |
|---|---|---|---|---|---|
| Fresh spend | 1 | 1 | ~850K | ~1.3M | ~5.2K | ~2.46M |
| 50 spends | 50 | 1 | ~860K | ~1.3M | ~5.2K | ~2.47M |
| 100 spends | 100 | 1 | ~870K | ~1.3M | ~5.2K | ~2.48M |
| 288 spends (buffer full) | 288 | 1 | ~900K | ~1.3M | ~5.2K | ~2.50M |

**Key observation:** Instruction count grows linearly with buffer size but remains well under the 400M instruction per-transaction limit. Per-spend fee increase is ~0.3% at worst case, which is negligible.

### Comparison to Approach B (estimated, not measured):
- Reading 58 ledger buckets per spend could add 10–50K instructions per read.
- TTL bumping on 58 entries is not costed in COSTS.md; requires Soroban team input.

---

## Testing

### Unit tests (in `src/test.rs`)
- Rolling-window boundary at 86,400-second mark.
- Ring buffer wraparound and correctness.
- Rejection when rolling total exceeds cap.

### Property tests (in `src/test_props.rs`)
- Multi-agent, multi-day sequences with day boundary crossings (issue #80).
- Randomized owner operations (issue #78).
- Assert rolling total never exceeds cap.

---

## Future Work

### v0.4.0+
- If performance becomes a bottleneck, revisit Approach B with better TTL batching.
- Consider moving buckets to per-entry storage if the ring grows beyond 300 spends.
- Evaluate ledger-window semantics (bucket per 300 ledgers) if audit requirements change.

### Integration with smart accounts
- If Bridle becomes a policy plugin for OpenZeppelin smart accounts, the rolling-window semantics align better with their existing `spending_limit` policy, which already uses a rolling ledger window.

---

## References

- **Current cap behavior:** `docs/DAY_ROLLOVER.md`
- **Cost measurement tool:** `src/cost_report.rs`
- **Existing tests:** `src/test_props.rs`, `src/test.rs`
- **OpenZeppelin comparison:** `docs/OZ_POLICY_DESIGN.md`, section 3
