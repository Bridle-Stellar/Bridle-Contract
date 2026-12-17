# UTC day rollover and the midnight 2x case

Bridle's daily cap is a **UTC calendar-day** cap, not a rolling 24-hour
window. The spend counter resets exactly at 00:00:00 UTC, whatever
happened in the preceding hours, and the reset needs no transaction: it is
computed lazily against the ledger timestamp on every read or spend (see
`day_start` and `effective_spend_state` in `src/policy.rs`).

That choice keeps the rules easy to explain ("the cap resets at midnight
UTC") but it has one unavoidable consequence: an agent can spend up to
**twice** the daily cap within a few minutes that straddle midnight. This
page shows the exact numbers, states plainly that the behaviour is allowed
today, and explains how to pick a cap if that matters to you.

## Timeline example

Policy: `daily_cap` = 1,000 XLM (`10,000,000,000` stroops) and
`per_call_max` = 300 XLM (`3,000,000,000` stroops). Earlier on day D the
agent already had four approved spends totalling 1,000 XLM (300 + 300 +
300 + 100), so the day's budget is exhausted.

| UTC time | Request | `spent_today` | `remaining_today` | Result |
|---|---|---|---|---|
| Day D 23:58:00 | 300 XLM | 700 → 1,000 | 0 | `Approved` |
| Day D 23:59:59 | 300 XLM | 1,000 | 0 | `Rejected(ExceedsDailyCap)` |
| Day D+1 00:00:00 | — (rollover) | 1,000 → **0** | **1,000** | automatic, no call needed |
| Day D+1 00:00:05 | 300 XLM | 0 → 300 | 700 | `Approved` |
| Day D+1 00:01:00 | 300 XLM | 300 → 600 | 400 | `Approved` |
| Day D+1 00:02:00 | 300 XLM | 600 → 900 | 100 | `Approved` |
| Day D+1 00:03:00 | 100 XLM | 900 → 1,000 | 0 | `Approved` |

Between **23:58:00 on day D and 00:03:00 on day D+1 — seven minutes — the
agent got 2,000 XLM approved against a 1,000 XLM/day cap.** Neither UTC day
exceeded its own cap: day D approved 1,000 XLM, day D+1 approved 1,000 XLM.

The per-call max only forced the burst into several calls. If the owner set
`per_call_max` equal to `daily_cap`, the same 2× exposure takes exactly two
calls: one at 23:59, one at 00:01. `get_spend_status()` makes the boundary
visible: `period_start` is the unix timestamp of the current day's
00:00:00 UTC, so a dashboard can tell when the counter last reset.

## Is the 2x case allowed today?

**Yes.** Spending a full cap just before 00:00 UTC and again just after is
allowed by the current contract. It is the documented calendar-day
semantics (threat model scenario S10), not a bug and not a race — the
counter is correct at every instant, it simply measures per UTC day.

Two things do bound it:

- The exposure window is short and its maximum is **2 × `daily_cap`**: you
  cannot collect more than the remainder of day D plus the full budget of
  day D+1 around the boundary.
- `per_call_max` does not remove the 2× case, but it forces it into several
  separate approvals, each visible as its own `spend_approved` event.

A rolling-window cap would remove the edge. It is designed in
[issue #81](https://github.com/Bridle-Stellar/Bridle-Contract/issues/81),
tracked for implementation in
[issue #82](https://github.com/Bridle-Stellar/Bridle-Contract/issues/82),
and the reasons for choosing calendar days are recorded as
[ADR-0003 in issue #31](https://github.com/Bridle-Stellar/Bridle-Contract/issues/31).
None of those are implemented in v0.x.

## Choosing a safer cap

Since the cap is per UTC day and a burst can double it, size the cap for
the worst short window you can tolerate, not for the daily total you
intend:

- **Halve your real tolerance.** If losing 600 XLM in a few minutes around
  midnight would be unacceptable, set `daily_cap` to 300 XLM, because that
  is the most a midnight burst can take beyond one day's budget.
- **Keep `per_call_max` well below `daily_cap`.** It doesn't remove the 2×
  case, but it caps any single approval, forces the burst into auditable
  steps, and limits damage from a single bad request at any hour.
- **Treat UTC midnight as a monitored window.** Alert on approvals between
  roughly 23:00 and 01:00 UTC if the agent has no legitimate reason to spend
  then; the kill switch blocks everything on the next call.
- **Watch the counter, not just the total.** `get_spend_status()` reports
  `period_start` and `spent_today`; an indexer sees the same numbers in
  every `spend_approved` event (`spent_today`, `remaining_today`).
- **If 2× is unacceptable, don't rely on the cap.** Fan out the agent's
  funds (small wallet balance, top-ups) and/or wait for the rolling-window
  design in issue #81.

## Where this comes from in the code

- `src/policy.rs` — `SECONDS_PER_DAY`, `day_start` (`ts / 86_400 *
  86_400`), and `effective_spend_state`, which treats a stored counter from
  an earlier day as "zero spent today" without writing anything.
- `src/lib.rs` — `check_and_record_spend` persists the rolled-over state
  only when it records an approval; `get_spend_status` reports the
  effective state for the current day.
- `docs/AUDIT_READINESS.md` (Known limitations) and
  `docs/THREAT_MODEL.md` (scenario S10) — the 2× case as a known limit.
