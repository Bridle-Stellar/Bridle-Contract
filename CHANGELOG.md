# Changelog

All notable changes to this contract are documented here. The format is
based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the
project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
While the version is 0.x, a minor version bump can change the on-chain
interface; `supported_interface()` reports the revision.

## [Unreleased]

### Added

- `check_and_record_spend_with_ref`: spend check with a 32-byte reference and
  a companion `spend_referenced` event (#97). `spend_approved` is unchanged.
- `set_agent_paused` and `RejectReason::AgentPaused`: pause one agent without
  stopping the others (#99). Interface revision 3: a new `RejectReason`
  variant changes the union old clients decode.
- `docs/OWNER_KEY_RECOVERY.md`: design comparison for owner key recovery (#98).
- `bridle-oz-policy/`: prototype crate implementing OpenZeppelin's `Policy` trait with
  the per-call max and kill switch (#100). Standalone, on soroban-sdk 28.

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
