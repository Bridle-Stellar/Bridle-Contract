# Per-function reference

One section for each of the 18 public functions of the Bridle contract, read
from `src/lib.rs` for v0.2.0 and cross-checked against `src/storage.rs`
(storage keys and limits), `src/events.rs` (event shapes) and `src/errors.rs`
(error codes). It answers, per function: who must sign, which storage it
touches, which event it emits, and which errors it can raise.

Wire-level encoding (argument shapes, `ScVal`, event topics/data) is in
[INTERFACE.md](INTERFACE.md); this file is about behaviour and permissions.

Two conventions used below:

- **Owner-only** means the function calls `require_auth()` on the address
  currently stored at `DataKey::Owner`, never on an address the caller
  supplies. Every function that reads the owner through `get_owner` also
  raises `NotInitialized` (2) if the contract has not been initialized.
- Every state-changing function calls `storage::bump`, extending the
  instance and code TTL to 30 days once it has fallen below 15 days. That
  is recorded as "bumps TTL" and is not repeated in the error column.

## Summary

| Function | Auth | Storage read | Storage written | Event | Contract errors |
|---|---|---|---|---|---|
| `initialize` | `owner` argument | `Owner` (existence only) | `Owner`, `Agents`, `Policy`, `Allowlist`, `SpendState` | — | 1, 3 |
| `check_and_record_spend` | `agent` argument | `Policy`, `Agents`, `Allowlist`, `SpendState` | `SpendState` (approved only) | `spend_approved` or `spend_rejected` | 2 |
| `preview_spend` | none | `Policy`, `Agents`, `Allowlist`, `SpendState` | — | — | 2 |
| `get_policy` | none | `Owner`, `Policy`, `Agents`, `Allowlist` | — | — | 2 |
| `is_agent` | none | `Owner` (existence only), `Agents` | — | — | 2 |
| `get_spend_status` | none | `Policy`, `SpendState` | — | — | 2 |
| `version` | none | — | — | — | — |
| `supported_interface` | none | — | — | — | — |
| `extend_ttl` | none | — | — (extends TTL only) | — | 2 |
| `update_daily_cap` | stored owner | `Owner`, `Policy` | `Policy` | `daily_cap_updated` | 2, 3 |
| `update_per_call_max` | stored owner | `Owner`, `Policy` | `Policy` | `per_call_max_updated` | 2, 3 |
| `add_allowlist_entry` | stored owner | `Owner`, `Allowlist` | `Allowlist` | `allowlist_entry_added` | 2, 4, 10 |
| `remove_allowlist_entry` | stored owner | `Owner`, `Allowlist` | `Allowlist` | `allowlist_entry_removed` | 2, 5 |
| `add_agent` | stored owner | `Owner`, `Agents` | `Agents` | `agent_added` | 2, 6, 11 |
| `remove_agent` | stored owner | `Owner`, `Agents` | `Agents` | `agent_removed` | 2, 7, 8 |
| `check_and_record_spend_with_ref` | `agent` argument | `Policy`, `Agents`, `PausedAgents`, `Allowlist`, `SpendState` | `SpendState` (approved only) | `spend_approved` then `spend_referenced`, or `spend_rejected` | 2 |
| `set_agent_paused` | stored owner | `Owner`, `Agents`, `PausedAgents` | `PausedAgents` | `agent_pause_changed` | 2, 7 |
| `set_kill_switch` | stored owner | `Owner`, `Policy` | `Policy` | `kill_switch_toggled` | 2 |
| `set_guardian` | stored owner | `Owner` | `Guardian` | `guardian_set` | 2 |
| `remove_guardian` | stored owner | `Owner`, `Guardian` | `Guardian` (removed) | `guardian_removed` | 2, 17 |
| `guardian_stop` | stored guardian | `Guardian`, `Policy` | `Policy` (`kill_switch`) | `guardian_stopped`, `kill_switch_toggled` | 2, 17 |
| `set_loosen_delay` | stored owner | `Owner`, `LoosenDelay`, `PendingChanges` | `LoosenDelay` or `PendingChanges` | `loosen_delay_updated` or `change_queued` | 13, 16 |
| `apply_pending_change` | none | `PendingChanges`, plus whatever the change touches | `PendingChanges` and the changed key | `change_applied` plus the change's own event | 2, 4, 6, 10, 11, 14, 15 |
| `cancel_pending_change` | stored owner | `Owner`, `PendingChanges` | `PendingChanges` | `change_cancelled` | 14 |
| `transfer_ownership` | stored owner | `Owner` | `PendingOwner` | `ownership_transfer_proposed` | 2 |
| `cancel_ownership_transfer` | stored owner | `Owner`, `PendingOwner` | `PendingOwner` (removed) | `ownership_transfer_cancelled` | 2, 9 |
| `accept_ownership` | pending owner | `PendingOwner`, `Owner` | `Owner`, `PendingOwner` (removed) | `ownership_transferred` | 2, 9, 12 |

All keys are instance-storage keys of `DataKey` in `src/storage.rs`. A
missing signature is a Soroban host error, not a contract error code; it is
not listed per function.

## Setup

### `initialize(owner, agent, token, daily_cap, per_call_max)`

One-time setup: stores the owner, registers the first agent, and writes the
starting policy. The kill switch starts `false` and the allowlist starts
empty.

- **Auth:** `owner` (the argument, not the transaction submitter).
- **Storage:** checks `Owner` does not exist yet; writes `Owner`, `Agents`
  (a one-element vec), `Policy` (`token`, caps, kill switch off),
  `Allowlist` (empty), `SpendState` (`period_start` = today's
  `day_start()`, `spent_today` = 0). Bumps TTL.
- **Events:** none.
- **Errors:** `1 AlreadyInitialized` if `Owner` is already set;
  `3 NonPositiveAmount` if `daily_cap` or `per_call_max` is `<= 0`. Both
  checks run before anything is written.

## Spending

### `check_and_record_spend(agent, destination, token, amount)`

Evaluates a spend and, when approved, advances the daily counter. It is the
only function that writes `SpendState`'s `spent_today`.

- **Auth:** `agent` (the argument). Soroban binds the signed authorization
  entry to this contract, this function and these exact arguments.
- **Storage:** reads `Policy`, `Agents`, `Allowlist`, `SpendState`; writes
  `SpendState` only when the outcome is `Approved`. Bumps TTL on every
  completed call, approved or rejected.
- **Events:** exactly one of `spend_approved` (carries the new
  `spent_today`/`remaining_today`) or `spend_rejected` (carries the
  `RejectReason`).
- **Errors:** `2 NotInitialized`. Policy failures are **not** errors: they
  return `SpendOutcome::Rejected(reason)` and the transaction still
  succeeds. Checks run in this order, first failure wins:
  1. `InvalidAmount` — `amount <= 0`
  2. `UnknownAgent` — `agent` is not in `Agents`
  3. `KillSwitchActive` — `Policy.kill_switch` is true
  4. `WrongToken` — `token` is not `Policy.token`
  5. `DestinationNotAllowed` — `destination` is not in `Allowlist`
  6. `ExceedsPerCallMax` — `amount > Policy.per_call_max`
  7. `ExceedsDailyCap` — `spent_today + amount > Policy.daily_cap`
     (also covers an `i128` overflow of that sum)

### `preview_spend(agent, destination, token, amount)`

Dry run of `check_and_record_spend` using the same internal rule function,
so the two cannot disagree for the same ledger state.

- **Auth:** none.
- **Storage:** reads `Policy`, `Agents`, `Allowlist`, `SpendState`; writes
  nothing, emits nothing and does not bump the TTL.
- **Events:** none.
- **Errors:** `2 NotInitialized`.
- **Caveat:** advisory only. State can change before the signed spend
  lands, and it does not check that `agent` can actually sign.

## Reads

### `get_policy()`

- **Auth:** none.
- **Storage:** reads `Owner`, `Policy`, `Agents`, `Allowlist`.
- **Events:** none.
- **Errors:** `2 NotInitialized`.
- **Returns:** `PolicySnapshot` (owner, agents, token, caps, kill switch,
  allowlist). It does not include a pending ownership transfer.

### `is_agent(address)`

- **Auth:** none.
- **Storage:** reads `Owner` (existence only), `Agents`. Writes nothing and
  does not extend the TTL.
- **Events:** none.
- **Errors:** `2 NotInitialized`.
- **Returns:** `true` if `address` is in the registered agent set, `false`
  otherwise, including for the owner, destinations and agents removed with
  `remove_agent`. Cheaper than `get_policy` when a client only needs to
  check membership.

### `get_spend_status()`

- **Auth:** none.
- **Storage:** reads `Policy`, `SpendState`.
- **Events:** none.
- **Errors:** `2 NotInitialized`.
- **Returns:** `SpendStatus` for the current UTC day. The stored counter
  is rolled over on read, so a counter from a previous day is reported as
  `spent_today = 0` without anyone calling a spend first. `remaining_today`
  is never negative: if the cap was lowered below today's spend, it is
  clamped to `0` while `spent_today` keeps the amount already spent.
  `preview_spend` and `check_and_record_spend` then reject every positive
  amount with `ExceedsDailyCap` until the next UTC day rolls the counter
  over, when `remaining_today` equals the current `daily_cap`.

### `version()`

- **Auth:** none. Works before `initialize`.
- **Storage:** none.
- **Events:** none.
- **Errors:** none.
- **Returns:** the crate version from `Cargo.toml` at compile time
  (`"0.2.0"` for this release).

### `supported_interface()`

- **Auth:** none. Works before `initialize`.
- **Storage:** none.
- **Events:** none.
- **Errors:** none.
- **Returns:** `INTERFACE_VERSION` (`2` for v0.2.0). Bumped only when a
  signature, `#[contracttype]`, event shape or error code changes.

## Liveness

### `extend_ttl()`

- **Auth:** none. Anyone may call it; the caller pays the rent.
- **Storage:** no data keys are read or written; it extends the instance
  and code TTL to the full 30 days (518,400 ledgers) whenever it is below
  that.
- **Events:** none.
- **Errors:** `2 NotInitialized`.
- **When to call:** state-changing calls already extend the TTL once it
  drops below 15 days; this is for long idle periods.

## Policy management (owner-only)

### `update_daily_cap(new_cap)`

- **Auth:** stored owner.
- **Storage:** reads `Owner`, `Policy`; writes `Policy` (`daily_cap`).
  Bumps TTL.
- **Events:** `daily_cap_updated(new_cap)`.
- **Errors:** `2 NotInitialized`; `3 NonPositiveAmount` if `new_cap <= 0`.

### `update_per_call_max(new_max)`

- **Auth:** stored owner.
- **Storage:** reads `Owner`, `Policy`; writes `Policy` (`per_call_max`).
  Bumps TTL.
- **Events:** `per_call_max_updated(new_max)`.
- **Errors:** `2 NotInitialized`; `3 NonPositiveAmount` if `new_max <= 0`.

### `add_allowlist_entry(destination, category)`

- **Auth:** stored owner.
- **Storage:** reads `Owner`, `Allowlist`; writes `Allowlist`. Bumps TTL.
- **Events:** `allowlist_entry_added(destination)` with `category` in the
  data map.
- **Errors:** `2 NotInitialized`; `4 DestinationAlreadyAllowed` if the
  destination is already present; `10 AllowlistFull` at
  `MAX_ALLOWLIST_ENTRIES` = 50. The duplicate check runs before the size
  check.
- **Note:** `category` is stored but not read by any rule in v0.x.

### `add_allowlist_entries(entries)`

- **Auth:** stored owner.
- **Storage:** reads `Owner`, `Allowlist`; writes `Allowlist` once. Bumps TTL.
- **Events:** one `allowlist_entry_added(destination)` per entry, in order.
- **Errors:** same as `add_allowlist_entry`, checked per entry; a
  destination repeated within the batch is `4 DestinationAlreadyAllowed`.
  All-or-nothing: on any error nothing is stored and no event is emitted.

### `remove_allowlist_entry(destination)`

- **Auth:** stored owner.
- **Storage:** reads `Owner`, `Allowlist`; writes `Allowlist`. Bumps TTL.
- **Events:** `allowlist_entry_removed(destination)`.
- **Errors:** `2 NotInitialized`; `5 DestinationNotFound` if absent.
  Past spends recorded against the destination are untouched.

### `add_agent(agent)`

- **Auth:** stored owner.
- **Storage:** reads `Owner`, `Agents`; writes `Agents`. Bumps TTL.
- **Events:** `agent_added(agent)`.
- **Errors:** `2 NotInitialized`; `6 AgentAlreadyRegistered` if present;
  `11 AgentLimitReached` at `MAX_AGENTS` = 10. The duplicate check runs
  before the size check.

### `remove_agent(agent)`

- **Auth:** stored owner.
- **Storage:** reads `Owner`, `Agents`; writes `Agents`. Bumps TTL.
- **Events:** `agent_removed(agent)`.
- **Errors:** `2 NotInitialized`; `8 CannotRemoveLastAgent` if only one
  agent is registered (checked first, even if `agent` is not registered);
  `7 AgentNotFound` otherwise if absent.
- **Note:** a removed agent loses membership immediately, including for
  already-signed but unsubmitted authorizations.

### `set_kill_switch(active)`

- **Auth:** stored owner.
- **Storage:** reads `Owner`, `Policy`; writes `Policy` (`kill_switch`).
  Bumps TTL.
- **Events:** `kill_switch_toggled(active)`.
- **Errors:** `2 NotInitialized` only.
- **Note:** takes effect on the next `check_and_record_spend`; no grace
  period.

## Loosening delay

With a delay set, `update_daily_cap`, `update_per_call_max`,
`add_allowlist_entry`, `add_allowlist_entries` and `add_agent` queue a
loosening change (`change_queued`) instead of applying it. Tightening
calls still apply at once. The full rules are in
[INTERFACE.md](INTERFACE.md#loosening-delay).

### `set_loosen_delay(new_delay)`

- **Auth:** stored owner.
- **Storage:** reads `Owner`, `LoosenDelay`; writes `LoosenDelay`, or
  `PendingChanges` and `NextChangeId` when the delay is being lowered.
- **Events:** `loosen_delay_updated(new_delay)`, or `change_queued` when
  lowering (lowering the delay is itself a loosening).
- **Errors:** `16 LoosenDelayTooLong`, `13 PendingChangesFull`.

### `apply_pending_change(id)`

- **Auth:** none. The owner authorized the change when queuing it.
- **Errors:** `14 PendingChangeNotFound`, `15 PendingChangeNotReady`, plus
  the errors of the underlying change if it no longer fits (for example
  `4 DestinationAlreadyAllowed`).

### `cancel_pending_change(id)`

- **Auth:** stored owner.
- **Errors:** `14 PendingChangeNotFound`.

## Guardian

A guardian is an optional address that can only turn the kill switch on.
Design and key guidance: [GUARDIAN_DESIGN.md](GUARDIAN_DESIGN.md).

### `set_guardian(guardian)`

- **Auth:** stored owner.
- **Storage:** writes `Guardian`. Bumps TTL. Replaces any previous guardian.
- **Events:** `guardian_set(guardian)`.

### `remove_guardian()`

- **Auth:** stored owner. The guardian cannot remove itself.
- **Errors:** `17 NoGuardian`.
- **Events:** `guardian_removed(guardian)`.

### `guardian_stop()`

- **Auth:** the stored guardian, never a caller-supplied address.
- **Storage:** reads `Guardian`, `Policy`; writes `Policy` (`kill_switch =
  true`). Bumps TTL.
- **Events:** `guardian_stopped(guardian)` and `kill_switch_toggled(true)`.
- **Errors:** `17 NoGuardian`.
- **Note:** idempotent. Only the owner can turn the kill switch back off.

## Ownership

### `transfer_ownership(new_owner)`

Step 1 of the two-step transfer: proposes `new_owner`. The current owner
keeps every privilege until `accept_ownership` succeeds.

- **Auth:** stored owner.
- **Storage:** reads `Owner`; writes `PendingOwner`
  (`new_owner`, `expires_at_ledger = ledger.sequence() +
  OWNERSHIP_TRANSFER_EXPIRY_LEDGERS`). Bumps TTL.
- **Events:** `ownership_transfer_proposed(current_owner)` with
  `pending_owner` and `expires_at_ledger` in the data map.
- **Errors:** `2 NotInitialized` only.
- **Note:** proposing again replaces any pending proposal and restarts the
  expiry clock. The expiry window is 120,960 ledgers (7 × 17,280, about
  7 days).

### `cancel_ownership_transfer()`

Withdraws the pending proposal. Also works after it has expired, so a
stale entry can always be cleared.

- **Auth:** stored owner.
- **Storage:** reads `Owner`, `PendingOwner`; removes `PendingOwner`.
  Bumps TTL.
- **Events:** `ownership_transfer_cancelled(current_owner)` with
  `pending_owner` in the data map.
- **Errors:** `2 NotInitialized`; `9 NoPendingOwner` if nothing is
  pending.

### `accept_ownership()`

Step 2: the pending owner claims the transfer. Only after this call does
the previous owner lose owner-only privileges.

- **Auth:** `PendingOwner.new_owner`.
- **Storage:** reads `PendingOwner` and `Owner`; writes `Owner` (the new
  owner) and removes `PendingOwner`. Bumps TTL.
- **Events:** `ownership_transferred(previous_owner)` with `new_owner` in
  the data map.
- **Errors:** `9 NoPendingOwner` if nothing is pending; `12
  PendingOwnerExpired` if `ledger.sequence() > expires_at_ledger`.
  Accepting is allowed up to and including the expiry ledger.

## Error codes

The numbers used above come from `src/errors.rs`:

| Code | Name | Raised by |
|---|---|---|
| 1 | `AlreadyInitialized` | `initialize` |
| 2 | `NotInitialized` | any state read before `initialize` |
| 3 | `NonPositiveAmount` | `initialize`, `update_daily_cap`, `update_per_call_max` |
| 4 | `DestinationAlreadyAllowed` | `add_allowlist_entry` |
| 5 | `DestinationNotFound` | `remove_allowlist_entry` |
| 6 | `AgentAlreadyRegistered` | `add_agent` |
| 7 | `AgentNotFound` | `remove_agent` |
| 8 | `CannotRemoveLastAgent` | `remove_agent` |
| 9 | `NoPendingOwner` | `cancel_ownership_transfer`, `accept_ownership` |
| 10 | `AllowlistFull` | `add_allowlist_entry` |
| 11 | `AgentLimitReached` | `add_agent` |
| 12 | `PendingOwnerExpired` | `accept_ownership` |

## Keeping this document in sync

`src/lib.rs` is the source of truth. Any change to a public signature, an
auth check, a storage key, an event or an error code must update this file
**and** [INTERFACE.md](INTERFACE.md) (wire format) in the same pull
request, and must bump `supported_interface` when the change alters the
interface. A quick review check: every `pub fn` in the `#[contractimpl]`
block should have exactly one section here, and the summary table should
still have 18 rows.
