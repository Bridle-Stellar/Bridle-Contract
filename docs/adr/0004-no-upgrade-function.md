# ADR-0004: No upgrade function

Status: accepted

## Context

v0.2.0 could not upgrade v0.1.0 in place: the storage layout of a pending
ownership transfer changed, and v0.1.0 has no upgrade function (see the
v0.2.0 note in [DEPLOYMENTS.md](../DEPLOYMENTS.md) and the
[CHANGELOG](../../CHANGELOG.md)).

## Decision

The contract exposes no function that replaces its own wasm. A new version
is a new deployment with a new contract ID.

## Consequences

- **Trust.** The owner cannot swap the logic under an agent or merchant.
  The rules a user inspected are the rules that run, which fits a contract
  whose job is to constrain spending. An upgrade function would let a
  compromised owner key remove the limits.
- **Cost.** Every release that touches storage means a fresh deployment:
  a new contract ID, empty state, and the owner re-running `initialize`,
  allowlist and agent setup. The old contract keeps its state and rules.
- **Repointing.** Bridle Backend and Bridle Frontend must be pointed at the
  new contract ID after each release. They should check
  `supported_interface()` (see [VERSIONING.md](../VERSIONING.md)) before
  sending transactions. The release steps are in
  [RELEASING.md](../RELEASING.md).
- **Alternative.** If in-place upgrades are ever wanted, they should be a
  deliberate, separately reviewed change, for example behind a time lock.
