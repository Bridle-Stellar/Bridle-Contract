# ADR-0002: Rejected spends return an outcome instead of reverting

Status: accepted

## Context

`check_and_record_spend` can decline a request: kill switch, destination
not allowlisted, per-call max, or daily cap. We had to choose between
trapping (reverting the transaction) and returning a value.

## Decision

A policy decision never panics. The function returns
`SpendOutcome::Approved { .. }` or `SpendOutcome::Rejected(reason)` and
emits a `spend_rejected` event for rejections. Only a missing
`agent.require_auth()` signature still fails the transaction, because that
is not a policy decision.

## Trade-off

- **Events recorded:** a successful transaction keeps its events, so every
  rejection appears on-chain as history. A reverted transaction rolls back
  its state and, on most RPC configurations, its events.
- **Failed transaction:** reverting would make a rejection impossible to
  miss, but the record would be lost.

## Consequences

- The relayer must read the outcome and must not forward payment on
  `Rejected`. A successful transaction does not mean the spend was approved.
- Dashboards can index `spend_rejected` events.

See the README section
[Why a rejected spend doesn't revert the transaction](../../README.md#why-a-rejected-spend-doesnt-revert-the-transaction).
