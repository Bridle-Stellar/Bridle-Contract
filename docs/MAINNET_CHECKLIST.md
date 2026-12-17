# Mainnet readiness checklist

**Bridle is not mainnet-ready.** The contract is testnet-only and
unaudited. This file records the open items that stand between the current
v0.2.0 deployment and a mainnet deployment, each marked not done or done
with evidence. Nothing below is a claim of readiness, and a checked item is
one that has been closed with a link to the work — not one that sounds
done.

Status legend: **Not done** (no evidence in this repo) · **Done —**
(evidence linked).

## Checklist

### 1. Independent security audit — Not done

No third-party audit has been performed. `docs/AUDIT_READINESS.md` states
this up front and lists what an auditor (or the SCF Audit Bank readiness
review) would need. CI runs `cargo fmt`, `clippy`, `test` and
`cargo audit`, but none of those is a Soroban-specific security review,
and no self-service scanner report has been recorded yet.

Evidence of the gap:
[AUDIT_READINESS.md](AUDIT_READINESS.md) — "No audit of this contract has
been done."

### 2. Key management — Not done

The contract enforces only `require_auth` on the stored owner and on the
signing agent. It has no notion of a hardware wallet, a multisig, or a
key-rotation policy; those are operational. The guidance now exists in
[KEY_MANAGEMENT.md](KEY_MANAGEMENT.md), but there is no evidence that an
owner key has been held on a hardware wallet or multisig account, and no
rotation drill has been run. A stolen owner key still controls everything
([THREAT_MODEL.md](THREAT_MODEL.md), S3).

Required evidence to close: written confirmation that the production
owner address is a hardware-wallet or multisig account, plus a completed
agent-rotation drill using `add_agent` / `remove_agent`.

### 3. Monitoring and alerting — Not done

Every spend decision and every policy change emits an event, and the event
shapes are documented in [EVENTS.md](EVENTS.md). What does not exist is an
indexer or alerting pipeline: nothing in this repo watches for
`kill_switch_toggled`, `ownership_transfer_proposed`, cap changes, or
approvals inside the midnight window, and there is no on-call owner for
those alerts ([DAY_ROLLOVER.md](DAY_ROLLOVER.md)).

Required evidence to close: a deployed indexer with alert rules for
policy-change events, `spend_rejected` spikes, and midnight-boundary
approvals.

### 4. TTL keeper — Not done

`extend_ttl` exists, needs no authorization, and tops the instance and
code TTL up to 30 days of ledgers
([INTERFACE.md](INTERFACE.md#storage-ttl)). On testnet it was run by hand
(`--send=yes`) as step 12 of
[DEPLOYMENTS.md](DEPLOYMENTS.md). No scheduled keeper job has been
deployed, so more than 30 days without a call or keeper still archives the
contract and takes the guardrails — including the kill switch — offline
until someone pays to restore it ([THREAT_MODEL.md](THREAT_MODEL.md), S5).

Required evidence to close: a scheduled keeper (cron or equivalent) with
an alert if a run is missed, exercised over at least one full TTL cycle.

### 5. Incident runbook — Not done

The controls needed during an incident exist — `set_kill_switch`,
`remove_agent`, `cancel_ownership_transfer` — but there is no written
runbook: who is authorized to act, how quickly, which events to check
first, how to rotate keys after a suspected compromise, and how to
communicate. Without one, the kill switch's speed depends on whoever
happens to be at a keyboard.

Required evidence to close: a runbook covering key compromise (owner and
agent), suspicious approvals, TTL/archival, and a post-incident review
step.

### 6. Cap choices — Not done

No mainnet token, owner, or policy has been chosen. The only real policy
ever exercised is the throwaway testnet one: 1,000 XLM/day, 300 XLM/call
([DEPLOYMENTS.md](DEPLOYMENTS.md)). Nobody has signed off on cap values
for a production agent, including the accepted 2× midnight exposure
([DAY_ROLLOVER.md](DAY_ROLLOVER.md)) and per-token denominations (caps are
in token units, not dollars — [THREAT_MODEL.md](THREAT_MODEL.md),
section 7).

Required evidence to close: a written cap decision for the production
token (daily cap, per-call max, allowlist categories) with the midnight
2× risk explicitly accepted or mitigated.

## Also required, tracked elsewhere

These are not duplicated here because another document owns them, but they
block mainnet just as much:

- Integration tests against a real SEP-41 token (currently missing;
  [AUDIT_READINESS.md](AUDIT_READINESS.md), Known limitations).
- One recommended self-service scanner run, with findings and a
  remediation plan recorded ([AUDIT_READINESS.md](AUDIT_READINESS.md)).
- A decision on the enforcement gap: whether the policy moves inside a
  smart account ([OZ_POLICY_DESIGN.md](OZ_POLICY_DESIGN.md),
  [THREAT_MODEL.md](THREAT_MODEL.md) section 4). Until then the relayer
  remains trusted to submit transfers only after `Approved`.

## Exit criteria

All six items above marked **Done** with linked evidence, a clean audit
with high/medium findings fixed, and the threat model re-reviewed against
the mainnet deployment. Until then, treat the status in the README
("testnet only, unaudited") as current.
