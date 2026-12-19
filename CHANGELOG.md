# Changelog

All notable changes to this contract are documented here. The format is
based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the
project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
While the version is 0.x, a minor version bump can change the on-chain
interface; `supported_interface()` reports the revision.

## [Unreleased]

### Added

- Loosening delay (interface revision 3). `set_loosen_delay(n)` makes
  raising the daily cap or per-call max, adding an agent, adding an
  allowlist entry and lowering the delay itself wait `n` ledgers.
  Tightening is immediate. New `apply_pending_change` (anyone, after the
  delay) and `cancel_pending_change` (owner); `get_policy` now also returns
  `loosen_delay_ledgers` and `pending_changes`; four new events and error
  codes 13-16. The default delay is 0, which keeps the old behaviour.
  See `docs/INTERFACE.md#loosening-delay` and threat S13.
- Guardian role: `set_guardian` / `remove_guardian` (owner) and
  `guardian_stop` (the guardian), a key that can only turn the kill switch
  on. `get_policy` returns `guardian`; three new events, error 17
  `NoGuardian`. Design in `docs/GUARDIAN_DESIGN.md`, threat S14.

- `docs/AUDIT_READINESS.md`: audit scope, invariants, known limitations
  and the SCF Audit Bank checklist with Bridle's current status.

### Security

- `cargo audit`: updated the yanked `pin-project-lite` 0.2.17 to 0.2.19,
  and documented 13 accepted advisories from soroban-sdk 27 dependencies
  in `.cargo/audit.toml` (see `docs/AUDIT_READINESS.md`).

## [0.2.0] - 2026-12-04

Interface revision 2. Requires a new deployment: the storage layout of
the pending ownership transfer changed and there is no upgrade path from
0.1.0. Testnet only, unaudited.

### Added

- `preview_spend(agent, destination, token, amount) -> SpendOutcome`: a
  read-only dry run of `check_and_record_spend` with no writes, events or
  auth. Both call one internal rule function.
- `extend_ttl()`: auth-free keeper call that extends the instance and code
  TTL to 518,400 ledgers (about 30 days).
- `cancel_ownership_transfer()`: owner withdraws a pending transfer.
- `version() -> String` and `supported_interface() -> u32` (returns `2`).
- Errors `AllowlistFull` (10), `AgentLimitReached` (11),
  `PendingOwnerExpired` (12).
- Event `ownership_transfer_cancelled`.
- Seeded property tests for the spend invariants, a wasm-based cost
  report, and CI jobs for `cargo audit`, reproducible wasm builds and
  coverage; Dependabot.
- Docs: `THREAT_MODEL.md`, `COSTS.md`, `BUILD_VERIFICATION.md`.

### Changed

- Every state-changing call extends the instance and code TTL to about 30
  days once it has fallen below about 15 days.
- The allowlist is capped at 50 destinations and the agent set at 10.
- Pending ownership transfers expire 120,960 ledgers (about 7 days) after
  they are proposed.
- `ownership_transfer_proposed` gains an `expires_at_ledger: u32` data
  field.
- An `i128` overflow in the daily-cap sum is now reported as
  `ExceedsDailyCap` instead of trapping.
- README no longer implies the contract enforces x402 payments atomically.
  The allowlist `category` is labelled reserved, not enforced in v0.x.

### Security

- Fixes state expiry: v0.1.0 never extended its TTL, so an idle contract
  could be archived and its kill switch made unusable until restored.
- Fixes unbounded lists that could grow the instance entry past the
  network's entry size limit and block every write.
- Fixes ownership proposals that stayed claimable forever.

## [0.1.0] - 2026-10-08

First testnet deployment (`CAICNEKY4YT7M2K56RTI47WBFAUE2KZRKHZIYPFPQWGB23DDERZJVUK5`).
Daily cap, per-call max, merchant allowlist, kill switch, agent set and
two-step ownership transfer. Not tagged in git; the deployment record is in
`docs/DEPLOYMENTS.md`.

[Unreleased]: https://github.com/Bridle-Stellar/Bridle-Contract/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/Bridle-Stellar/Bridle-Contract/releases/tag/v0.2.0
