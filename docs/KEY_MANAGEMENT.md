# Key management guide: owner and agent keys

Bridle involves two keys, and they are not interchangeable:

| Key | What it can do | What the contract checks |
|---|---|---|
| **Owner key** | Change every rule, manage agents, transfer ownership | `owner.require_auth()` against the *stored* owner address |
| **Agent key** | Request spends via `check_and_record_spend` | `agent.require_auth()` plus membership in the registered agent set |

Read what the contract does and does not guarantee before relying on any
of this: the contract **enforces authorization** with Soroban
`require_auth`, but it does not generate, store, rotate, or recover keys,
and it cannot stop a stolen agent key from signing token transfers
directly ([THREAT_MODEL.md](THREAT_MODEL.md), S2 and S3). The advice below
is operational practice, not an on-chain guarantee.

## Owner key

The owner key controls `update_daily_cap`, `update_per_call_max`,
`add_allowlist_entry`, `remove_allowlist_entry`, `add_agent`,
`remove_agent`, `set_kill_switch`, `transfer_ownership` and
`cancel_ownership_transfer`. Every one of those checks the address
*currently stored* as owner, never a caller-supplied parameter — so no
other key, including an agent's, can satisfy them.

Where the owner key should live:

- **A hardware wallet, or a Stellar multisig account.** The contract owner
  is just an `Address`; a multisig account address works as owner, and its
  threshold rules then govern every policy change. This is the mitigation
  recommended in the threat model for S3 (stolen owner key).
- **Only on the owner's device**, used through the Frontend / Freighter.
  The owner key should never be loaded onto the machine running the
  relayer or the agent.

Watch for owner-key activity: every policy change emits an event
(`daily_cap_updated`, `per_call_max_updated`, `kill_switch_toggled`,
`allowlist_entry_added`, `allowlist_entry_removed`, `agent_added`,
`agent_removed`, and the three ownership events — see
[EVENTS.md](EVENTS.md)). An unexplained event is the signal that the
owner key may be compromised; there is no recovery built into the
contract, and the fastest response is an ownership move to a key you
control, if you still have the owner key.

### Rotating the owner key

Use only the two-step transfer that already exists:

1. With the current owner key, call `transfer_ownership(new_owner)`. This
   proposes the new address and emits `ownership_transfer_proposed` with
   an `expires_at_ledger` 120,960 ledgers out (about 7 days).
2. With the **new** owner key, call `accept_ownership()` before that
   ledger. Only then does the old key lose its owner-only privileges.
3. If the new address was wrong, the current owner calls
   `cancel_ownership_transfer()` and proposes again.

Policy control stays with the current owner until step 2, so a mistyped or
unreachable new-owner address cannot lock the contract out of policy
changes — the proposal simply expires, or is cancelled. If a proposal is
made and forgotten, it cannot be claimed after `expires_at_ledger`
(`accept_ownership` fails with `PendingOwnerExpired`).

## Agent key

The agent key signs every spend request (`check_and_record_spend`) and, in
Bridle's model, is the key on the funded wallet the payments come from.
It can only *ask*; it cannot change caps, the allowlist, the kill switch,
ownership, or the agent set.

Where the agent key should live:

- **One dedicated key per agent instance.** The contract allows up to 10
  registered agents with `add_agent`; give each agent its own key rather
  than sharing one, so revoking one doesn't disturb the others.
- **Scoped and isolated.** The agent key should exist only on the agent's
  host, be used for nothing else, and never be stored in the relayer, in
  CI, or in a repository.
- **Funded lightly.** Keep only the balance the agent should be able to
  spend between top-ups. This is the practical mitigation for S2: a
  stolen agent key can sign a transfer straight to the token contract,
  bypassing the policy entirely, and the contract cannot see or block
  that transfer. A small balance bounds the loss.

What the policy still buys you: while the key is registered and used
through the relayer, every request is capped by `daily_cap`,
`per_call_max`, the allowlist and the kill switch, and every decision
leaves an event. A removed agent's signed-but-unsubmitted authorizations
fail the membership check on submission.

### Rotating an agent key

Use only `add_agent` and `remove_agent`:

1. With the owner key, call `add_agent(new_agent_address)`. This fails if
   the address is already registered or the set already has 10 agents.
2. Move the agent process to the new key (and, if it is a new wallet,
   move the funds you intend to keep — see the caveat below).
3. With the owner key, call `remove_agent(old_agent_address)`. It
   immediately stops approvals for the old key and emits
   `agent_removed`. It refuses to remove the **last** registered agent
   (`CannotRemoveLastAgent`) — register a second agent first. Do not use
   removal to stop all spending; flip the kill switch instead.
4. Confirm with `get_policy()`: the `agents` vector should list only the
   keys you intend to keep.

Sequence add-then-remove deliberately: during the overlap both keys can
request spends, which is safer than a gap where the agent cannot spend at
all. There is no atomic "replace" and no way to edit an address in place.

Caveat: because the agent key is the funded wallet, rotating it means
pointing the agent at a *new* wallet. Any balance still in the old wallet
is not protected by `remove_agent` — removal only revokes Bridle
approvals. Sweep the old wallet as part of the rotation.

## What never to do

- **Never reuse the owner key as an agent key, or vice versa.** Ownership
  and spend approval are separate roles by design.
- **Never put the owner key on the relayer or the agent host.** A
  compromised relayer is expected to attempt this (S1); don't hand it the
  key that removes every limit.
- **Never use a custodial exchange address or a shared team wallet as
  owner.** You need to sign owner transactions yourself, and a stolen or
  frozen custodian key means losing policy control.
- **Never rely on the daily cap to protect a directly-held agent balance.**
  Direct transfers never touch this contract (S2).
- **Never commit keys, seeds, or `stellar keys` stores to a repository**,
  or paste them into issues, CI logs, or chat.
- **Never propose ownership to an address you don't control**, and don't
  leave a proposal live longer than needed — cancel it if the plan
  changes.
- **Never assume the contract can recover a lost key.** If the owner key
  is lost, policy control is lost; the only path forward is a new
  deployment and a new contract ID (there is no upgrade function).

## What this guide does not claim

The contract does not enforce that the owner is a hardware wallet or a
multisig, does not enforce the 10-agent limit as a security boundary
beyond its list bound, and does not stop payments that skip Bridle. This
guide describes how to use the keys so that the contract's actual checks —
owner authorization, agent authorization, membership, caps, allowlist and
kill switch — are the ones standing between an agent and its wallet.
