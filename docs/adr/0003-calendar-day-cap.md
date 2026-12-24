# ADR-0003: Calendar-day caps instead of rolling windows

Status: accepted

## Context

The daily cap needs a window. Options are a UTC calendar day or a rolling
window. OpenZeppelin's `stellar-accounts` spending-limit policy uses a
rolling ledger-window total, with no per-call max or kill switch (see the
module docs in [src/lib.rs](../../src/lib.rs)).

## Decision

The cap resets at 00:00 UTC. The running total is rolled over lazily on
read, a pattern taken from OpenZeppelin's approach, so no scheduled reset
is needed.

## Consequences

- **Easy to explain.** "1,000 per day, resetting at midnight UTC" is
  something an owner can check.
- **Downside: a 2x edge.** An agent can spend the full cap just before
  midnight and the full cap again just after, so up to twice the daily cap
  can move within a short span. The owner should size the cap, and the
  per-call max, with that in mind.
- **Not rolling.** A rolling window would remove the edge but is harder
  for owners to reason about and needs more state.
- Rolling windows are tracked in the design issue
  [#81](https://github.com/Bridle-Stellar/Bridle-Contract/issues/81) and
  the feature issue
  [#82](https://github.com/Bridle-Stellar/Bridle-Contract/issues/82).
