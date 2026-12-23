# Audit readiness

**No audit of this contract has been done.** This page collects what an
auditor (or the SCF Audit Bank readiness review) would need, and is honest
about what is still missing. The consolidated list of what blocks a mainnet
deployment is in [MAINNET_CHECKLIST.md](MAINNET_CHECKLIST.md).

## Scope

Contract code, v0.2.0, soroban-sdk 27.0.6. Line counts include comments
and docs (as of the v0.2.0 release prep).

| File | Lines | Contents |
|---|---|---|
| `src/lib.rs` | 695 | All entry points and `evaluate_spend`, the one rule function |
| `src/storage.rs` | 265 | Storage keys, types, TTL constants and `bump`, list limits |
| `src/policy.rs` | 109 | Day rollover (`day_start`, `effective_spend_state`), `RejectReason`, `SpendOutcome` |
| `src/events.rs` | 252 | Every event |
| `src/errors.rs` | 50 | Error codes 1–12 |

Out of scope: `src/test.rs`, `src/test_props.rs`, `src/cost_report.rs`
(test only), and the Backend and Frontend repositories.

Entry points, by risk:

| Function | Auth | Writes |
|---|---|---|
| `check_and_record_spend` | agent | spend counter (on approval), TTL |
| `transfer_ownership`, `accept_ownership`, `cancel_ownership_transfer` | owner / pending owner | owner, pending owner |
| `set_kill_switch`, `update_daily_cap`, `update_per_call_max` | owner | policy |
| `add_allowlist_entry`, `remove_allowlist_entry`, `add_agent`, `remove_agent` | owner | lists |
| `initialize` | owner (once) | everything |
| `extend_ttl` | none | TTL only |
| `preview_spend`, `get_policy`, `get_spend_status`, `version`, `supported_interface` | none | nothing |

## Build and test

```bash
rustup target add wasm32v1-none
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test                                   # 42 tests, ~35 s (property tests dominate)
cargo build --target wasm32v1-none --release
# Worst-case resource report against the release wasm:
cargo test --release cost_report -- --ignored --nocapture
```

CI runs all of the above (except the cost report) plus `cargo audit`, a
reproducible-build check and coverage. Verifying a deployed wasm:
[BUILD_VERIFICATION.md](BUILD_VERIFICATION.md).

## Invariants

Checked by seeded randomized tests in `src/test_props.rs` (32 seeds × 200
steps) and by unit tests in `src/test.rs`:

1. Approved spend in a UTC day never exceeds the daily cap in effect at
   each approval.
2. No approved spend exceeds the per-call max.
3. Nothing is approved while the kill switch is on.
4. Non-allowlisted destinations are never approved.
5. The daily counter equals the sum of that day's approvals and resets
   exactly at each UTC day boundary.
6. `preview_spend` returns the same outcome as `check_and_record_spend`
   and changes no state.
7. Only the stored owner can change policy, lists or ownership; only the
   pending owner can accept, and only before `expires_at_ledger`.
8. The counter is written only by `check_and_record_spend`.

## Known limitations

From [THREAT_MODEL.md](THREAT_MODEL.md):

- The contract decides and records; it doesn't move funds. The transfer is
  a second transaction submitted by the relayer, so a compromised relayer,
  a facilitator, or a stolen agent key can move funds without asking it.
- A stolen owner key controls everything; there is no recovery inside the
  contract. Where each key should live and how to rotate it is in
  [KEY_MANAGEMENT.md](KEY_MANAGEMENT.md).
- Calendar-day caps allow up to 2× `daily_cap` around midnight UTC. The
  timeline and the mitigation advice are in
  [DAY_ROLLOVER.md](DAY_ROLLOVER.md).
- No upgrade function: fixes need a new deployment and a new contract ID.
- `category` on allowlist entries is stored but not enforced.
- The wasm hash is reproducible only on the same OS, rustc and
  `CARGO_HOME` ([BUILD_VERIFICATION.md](BUILD_VERIFICATION.md)).
- Integration tests against a real Stellar Asset Contract are now in
  `src/test_token_integration.rs`. They cover the full approve-then-transfer
  flow (approved spend followed by `token.transfer` moves balances) and
  four rejection paths (daily cap, per-call max, unlisted destination, kill
  switch), each asserting that balances are unchanged. The testnet run in
  [DEPLOYMENTS.md](DEPLOYMENTS.md) was done by hand.
- **Accepted dependency advisories.** `cargo audit --deny warnings` runs
  in CI. 13 RustSec advisories in crates pulled in by soroban-sdk 27.0.6
  are ignored in `.cargo/audit.toml`, each with its reason; the
  maintainer accepted them on 2026-12-05. None has a semver-compatible
  fix:
  - `heapless` 0.8.0, 9 "unsound" advisories (RUSTSEC-2026-0574 to 0582).
    The only one that reaches the contract wasm, via
    `stellar-strkey` 0.0.16. strkey uses only `heapless::String` and
    `heapless::Vec` on `u8` data, and the contract is built with
    `panic = "abort"`, so the affected APIs and unwinding paths aren't
    used. soroban-sdk 30 moves to the fixed `heapless` 0.9.4.
  - Test host only, never in the wasm: `crypto-bigint` 0.5.5
    (RUSTSEC-2026-0387), `curve25519-dalek` 4.1.3/5.0.0
    (RUSTSEC-2026-0620), `paste` unmaintained (RUSTSEC-2024-0436).
  - Locked but never built: `chrono` unmaintained (RUSTSEC-2026-0543).

  The yanked `pin-project-lite` 0.2.17 was updated to 0.2.19 instead of
  being ignored. Upgrading soroban-sdk needs stellar-cli 30+
  (`stellar contract build`), a cost re-measurement and a new deployment.

## SCF Audit Bank checklist

Requirements read on 2026-12-04 from the official pages. None of them
showed a "last updated" date, so check again before applying:

- Program page: <https://stellar.org/grants-and-funding/soroban-audit-bank>
- Official rules: <https://stellar.gitbook.io/scf-handbook/supporting-programs/audit-bank/official-rules>
- Readiness checklist: <https://stellar.gitbook.io/scf-handbook/supporting-programs/audit-bank/audit-readiness-checklist>

| Requirement (paraphrased from the pages above) | Status for Bridle |
|---|---|
| Project funded by SCF; companies with other commercial SDF grants are not eligible | **Not established.** No SCF funding is recorded in this repo. This is a hard precondition. |
| Passes KYC and sanctions checks | Not started |
| In a priority category, or meets traction criteria (e.g. 10K MAA or $100K TVL/volume) | **Open question.** Bridle is infrastructure-like but has no mainnet usage. |
| Code in audit scope complete, nearly mainnet-ready, audit needed within 4–6 weeks | Partially. Scope above is stable at v0.2.0; mainnet readiness depends on closing the enforcement gap in the threat model. |
| Extensive tests, and deployed on testnet | Yes: 42 tests including property tests; testnet deployment in [DEPLOYMENTS.md](DEPLOYMENTS.md) |
| Integration tests included and executed | **Done.** `src/test_token_integration.rs` registers a Stellar Asset Contract, runs the full approve-then-transfer flow, and asserts balances for both the approval and four rejection paths. |
| Repository well organized and understandable | Yes, see README and `docs/` |
| Threat model (STRIDE), checked against a data flow diagram | Yes: [THREAT_MODEL.md](THREAT_MODEL.md) has both |
| Data flow diagram with trust boundaries and data entities | Yes, THREAT_MODEL.md section 3 |
| Results from one self-service tooling option, with findings and a remediation plan for critical/high/medium | **Missing.** CI has `cargo audit` and clippy, but neither is a Soroban-specific scanner; pick one from the program's recommended tools and record its report here. |
| Able to pay the 5% co-pay (refundable if critical/high/medium findings are fixed within 20 business days) | Maintainer decision |
| Responsive during the audit | Maintainer commitment |

Application: per the program page, SCF-funded projects get an invite by
email or contact `communityfund@stellar.org`; audit questions go to
`sorobanaudits@stellar.org`.

## Before applying, at minimum

1. Establish SCF funding eligibility (hard requirement).
2. ~~Add integration tests against a real SEP-41 token (or the Stellar
   Asset Contract) covering the full Backend flow.~~ Done in
   `src/test_token_integration.rs`.
3. Run one recommended self-service scanner and record findings and the
   remediation plan here.
4. Decide on the enforcement gap (smart-account policy or not), because it
   changes the audit scope.
