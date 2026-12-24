# Design: a guardian role that can only turn the kill switch on

Status: implemented (issue #95). This document is the design the code
follows; the wire format is in [INTERFACE.md](INTERFACE.md).

## Problem

The owner key controls every rule, so it has to be protected like a
treasury key: hardware wallet, multisig, rarely online. That is the
opposite of what an incident response needs. When an operator sees an
agent misbehaving at 3 a.m., the only emergency control is
`set_kill_switch(true)`, and it needs the owner key.

A separate, low-privilege key that can **only stop spending** can live
somewhere convenient (a monitoring service, an on-call phone wallet, a
hot key in a bot) because the worst thing it can do is stop the agent.

## The role

One optional **guardian** address.

| Question | Answer |
|---|---|
| Who sets it? | The owner, with `set_guardian(guardian)`. Replaces any previous guardian. |
| Who removes it? | The owner, with `remove_guardian()`. The guardian cannot remove or replace itself. |
| What can the guardian do? | Exactly one thing: `guardian_stop()`, which sets `kill_switch = true`. |
| What can it not do? | Turn the kill switch off, change caps, edit the allowlist or agents, queue or apply changes (see the loosening delay in [INTERFACE.md](INTERFACE.md#loosening-delay)), change the guardian, or transfer ownership. |
| How many? | One. A set would grow the instance entry (see [COSTS.md](COSTS.md)) for little gain; a team that wants several people to be able to stop spending makes the guardian a multisig account. |

Calling `guardian_stop` when the kill switch is already on is a no-op that
still succeeds, so a monitor that fires twice cannot error out.

## Why it cannot loosen anything

The guardian's whole write path is one assignment, `kill_switch = true`,
and it never reads or writes any other policy field. There is no
`guardian_resume`. The only way back to spending is
`set_kill_switch(false)`, which requires the owner's authorization.
Setting a guardian is not a loosening either: it adds a way to *stop*
spending, so it is applied immediately and is not subject to the
loosening delay.

## Storage

One new instance-storage key:

```text
DataKey::Guardian -> Address        (absent when no guardian is set)
```

Absent means "no guardian", which is also the state of every deployment
that predates the role. `get_policy` returns it as `guardian:
Option<Address>`, so a dashboard can show who can stop the agent.

## Entry points

| Function | Auth | Effect |
|---|---|---|
| `set_guardian(guardian: Address)` | owner | Stores `guardian`, emits `guardian_set`. |
| `remove_guardian()` | owner | Removes it, emits `guardian_removed`. Fails with `NoGuardian` if none is set. |
| `guardian_stop()` | the stored guardian | Sets `kill_switch = true`, emits `guardian_stopped(guardian)` and `kill_switch_toggled(true)`. Fails with `NoGuardian` if none is set. |

`guardian_stop` calls `require_auth()` on the **stored** guardian, never on
a caller-supplied address, the same pattern every owner function uses.

## Events

| Event | Topics | Data |
|---|---|---|
| `guardian_set` | `guardian: Address` | none |
| `guardian_removed` | `guardian: Address` | none |
| `guardian_stopped` | `guardian: Address` | none |

`guardian_stop` also publishes the existing `kill_switch_toggled(true)` so
indexers that only follow that event keep working; `guardian_stopped` tells
them *who* did it.

## Interaction with the owner

- **Owner turns the kill switch off after a guardian stop.** Expected and
  intended: the owner reviews the incident and resumes. Nothing in the
  guardian role blocks it.
- **Ownership transfer.** The guardian is not tied to the owner, so it
  survives `accept_ownership`. A new owner should read `get_policy().guardian`
  and replace or remove it if they do not trust it.
- **Owner and guardian are the same address.** Allowed, because the contract
  cannot tell whether two addresses share an operator, but pointless; the
  key guidance below says to keep them separate.
- **Loosening delay.** `guardian_stop` takes effect at once. `set_guardian`
  and `remove_guardian` are immediate as well.

## Revocation

The owner calls `remove_guardian()`, which takes effect on the next ledger.
If a guardian key leaks, the damage is limited to the agent stopping; the
owner turns the kill switch off and removes the guardian in two calls.

## Key handling guidance

- Keep the guardian key **separate** from the owner key and from the agent
  key. If it shares a key with either, it adds nothing.
- Use it from the place that detects trouble: an alerting service, a
  monitoring bot or an on-call phone wallet. It does not need to be a
  hardware wallet, because it cannot move or unlock anything.
- Treat a leaked guardian key as an availability incident, not a loss of
  funds: rotate it with `set_guardian`.
- A multisig account is a valid guardian when several people should be
  able to stop spending.
- Rehearse it. Calling `guardian_stop` on testnet before relying on it is
  cheap, and it is easy to forget to fund the guardian account for fees.

## Threat-model changes

To fold into [THREAT_MODEL.md](THREAT_MODEL.md) when the role ships:

| Scenario | What the attacker can do | Outcome |
|---|---|---|
| **Stolen guardian key** | Call `guardian_stop` and stop the agent; nothing else. | **Denial of service only**, ended by the owner (`set_kill_switch(false)`, `remove_guardian`). No funds at risk. |
| **Stolen owner key** | Replace or remove the guardian, as it can already do everything else. | Unchanged from S3; the guardian adds no new owner power. |
| **Guardian never used** | n/a | Not a threat, but a guardian that is set and unfunded or unmonitored gives false comfort. Rehearse it. |

Updates to existing text: section 2 (actors) gains the guardian as an
actor with one capability; section 7 keeps "a stolen owner key" as out of
scope, since a guardian can stop spending but cannot recover from an owner
compromise.

## Interface impact

New functions, three events, error `17 NoGuardian` and a `guardian` field
on `PolicySnapshot`. These change the public interface, so they go into the
same interface revision as the loosening delay (3) and into
[INTERFACE.md](INTERFACE.md) with the implementation.

## Out of scope

- A guardian that can also *cancel* queued loosening changes. That seems
  natural, but it is a different power from "stop spending" and should be
  its own design.
- Several guardians, time-limited guardians, or a guardian that can stop
  only one agent.
