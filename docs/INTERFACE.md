# Bridle Contract Interface

## RejectReason Order

| Code | Name | Functions Raising It | Cause | Fix |
|------|------|----------------------|-------|-----|
| 1  | `AlreadyInitialized`        | `initialize`                                           | `initialize` was called on a contract that already has an owner. | Deploy a fresh contract instance instead. |
| 2  | `NotInitialized`            | any call before `initialize`                           | A read or write arrived before `initialize` ran. | Call `initialize` first. |
| 3  | `NonPositiveAmount`         | `initialize`, `update_daily_cap`, `update_per_call_max` | A cap, max, or amount argument was zero or negative. | Pass a value ≥ 1. |
| 4  | `DestinationAlreadyAllowed` | `add_allowlist_entry`, `add_allowlist_entries`         | The destination address is already on the allowlist. | Skip the duplicate or call `remove_allowlist_entry` first. |
| 5  | `DestinationNotFound`       | `remove_allowlist_entry`                               | The destination address is not on the allowlist. | Verify the address before removing. |
| 6  | `AgentAlreadyRegistered`    | `add_agent`                                            | The agent address is already in the registered agent set. | Skip the duplicate. |
| 7  | `AgentNotFound`             | `remove_agent`                                         | The agent address is not in the registered agent set. | Verify the address before removing. |
| 8  | `CannotRemoveLastAgent`     | `remove_agent`                                         | Removing this agent would leave the contract with no agents at all. | Add a replacement agent first. |
| 9  | `NoPendingOwner`            | `accept_ownership`, `cancel_ownership_transfer`        | No pending ownership transfer exists. | Nothing to do — the previous proposal was already accepted, cancelled, or never created. |
| 10 | `AllowlistFull`             | `add_allowlist_entry`, `add_allowlist_entries`         | The allowlist already contains `MAX_ALLOWLIST_ENTRIES` (50) entries. | Remove an existing entry first. |
| 11 | `AgentLimitReached`         | `add_agent`                                            | The agent set already contains `MAX_AGENTS` (10) addresses. | Remove an existing agent first. |
| 12 | `PendingOwnerExpired`       | `accept_ownership`                                     | The pending owner did not call `accept_ownership` before `expires_at_ledger`. | The current owner must call `transfer_ownership` again to issue a new proposal. |

These are hard failures — the transaction fails, nothing is recorded, no event is emitted.
They surface as `Error(Contract, #N)`.

A missing `require_auth` signature is also a hard failure, raised by the Soroban host's
auth framework as an `InvalidAction` host error, not by one of the codes above.
Don't match on it by contract code.

This is the exact wire format of everything the contract returns and emits,
for anyone decoding it off-chain (Bridle Backend, indexers, dashboards).
It's taken from two sources, not written from memory:

1. **The contract spec embedded in the built wasm**, which is what every
   Soroban SDK and the CLI use to encode and decode calls:
   ```bash
   cargo build --target wasm32v1-none --release
   stellar contract info interface \
     --wasm target/wasm32v1-none/release/bridle_contract.wasm --output json-formatted
   ```

2. **Real values read back from the testnet deployment** in
   [DEPLOYMENTS.md](DEPLOYMENTS.md): v0.1.0 contract
   `CAICNEKY4YT7M2K56RTI47WBFAUE2KZRKHZIYPFPQWGB23DDERZJVUK5` for most
   examples (their shapes are unchanged in v0.2.0), and v0.2.0 contract
   `CB37KG4IANPFXWKGP47LX5Y64P7PK6YY7IO4I6423E65ETTFRS6APTPU` for the
   ownership events, which changed. Read via Soroban
   RPC `getTransaction`, `simulateTransaction` and `getEvents` with
   `"xdrFormat": "json"`. The JSON below is the stellar-xdr JSON form of
   each `ScVal`.

If you change a `#[contracttype]`, `#[contractevent]` or a function
signature, regenerate the spec and update this file in the same PR.

## Keeping this file in sync

CI builds the wasm, extracts its contract spec with `stellar contract info
interface --output json`, and compares every function in it with the
[Functions](#functions) table below: name, argument names and types, and
return type. The `INTERFACE.md matches the built spec` job fails when a
function was added, removed, renamed or retyped and the table was not
updated, and prints the difference:

```text
- get_policy() -> PolicySnapshot    (in docs/INTERFACE.md, not in the built contract)
+ get_policy2() -> PolicySnapshot    (in the built contract, missing from docs/INTERFACE.md)
```

`-` lines are in this file only, `+` lines are in the built contract only.

**To fix it,** edit the Functions table so it matches the `+` lines, using
the same type spelling as the table (`Address`, `i128`, `Vec<AllowlistEntry>`,
`()` for no return value), and commit it in the same PR. Update the affected
types, errors and events sections too; the check only covers the function
table. To run it locally:

```bash
cargo build --target wasm32v1-none --release
stellar contract info interface \
  --wasm target/wasm32v1-none/release/bridle_contract.wasm \
  --output json > spec.json
python3 scripts/check_interface.py spec.json docs/INTERFACE.md
```

## Encoding rules

These are how soroban-sdk maps the Rust types in this contract onto
`ScVal`. Every example below follows them.

| Rust shape | ScVal |
|---|---|
| `struct` with named fields (`#[contracttype]`) | `ScMap` with one entry per field. Keys are `ScSymbol` field names, **sorted by key** (not in declaration order). |
| `enum` unit variant, e.g. `RejectReason::WrongToken` | `ScVec` holding one element, `[Symbol("WrongToken")]` |
| `enum` tuple variant, e.g. `SpendOutcome::Approved(r)` | `ScVec` `[Symbol("Approved"), <r encoded>]` |
| `i128` | `ScVal::I128`. The CLI and stellar-xdr JSON print it as a decimal **string**. |
| `u64` | `ScVal::U64`. stellar-xdr JSON prints a string; the CLI's decoded output prints a number. |
| `Address` | `ScVal::Address`. `G…` for accounts, `C…` for contracts. |
| `Symbol` | `ScVal::Symbol` |
| `Vec<T>` | `ScVec` of `T` |

## Functions

| Function | Arguments | Returns |
|---|---|---|
| `initialize` | `owner: Address, agent: Address, token: Address, daily_cap: i128, per_call_max: i128` | `()` |
| `check_and_record_spend` | `agent: Address, destination: Address, token: Address, amount: i128` | `SpendOutcome` |
| `check_and_record_spend_with_ref` | `agent: Address, destination: Address, token: Address, amount: i128, reference: BytesN<32>` | `SpendOutcome` |
| `preview_spend` | `agent: Address, destination: Address, token: Address, amount: i128` | `SpendOutcome` |
| `set_agent_paused` | `agent: Address, paused: bool` | `()` |
| `get_policy` | none | `PolicySnapshot` |
| `is_agent` | `address: Address` | `bool` |
| `get_spend_status` | none | `SpendStatus` |
| `get_agent_spend_status` | `agent: Address` | `AgentSpendStatus` |
| `version` | none | `String` (e.g. `"0.2.0"`) |
| `supported_interface` | none | `u32` (`3` for the loosening-delay revision, `2` for v0.2.0) |
| `update_daily_cap` | `new_cap: i128` | `()` |
| `set_agent_daily_cap` | `agent: Address, daily_cap: i128` | `()` |
| `clear_agent_daily_cap` | `agent: Address` | `()` |
| `update_per_call_max` | `new_max: i128` | `()` |
| `add_allowlist_entry` | `destination: Address, category: Symbol` | `()` |
| `add_allowlist_entries` | `entries: Vec<AllowlistEntry>` | `()` |
| `remove_allowlist_entry` | `destination: Address` | `()` |
| `add_agent` | `agent: Address` | `()` |
| `remove_agent` | `agent: Address` | `()` |
| `set_kill_switch` | `active: bool` | `()` |
| `set_guardian` | `guardian: Address` | `()` |
| `remove_guardian` | none | `()` |
| `guardian_stop` | none | `()` |
| `set_loosen_delay` | `new_delay: u32` | `()` |
| `apply_pending_change` | `id: u32` | `()` |
| `cancel_pending_change` | `id: u32` | `()` |
| `transfer_ownership` | `new_owner: Address` | `()` |
| `cancel_ownership_transfer` | none | `()` |
| `accept_ownership` | none | `()` |
| `extend_ttl` | none | `()` |

`()` is `ScVal::Void` on the wire.

### Version checks

`version()` returns the crate version from `Cargo.toml` as an `ScString`.
`supported_interface()` returns an integer revision that changes only when
a signature, type, event or error code changes: `2` for v0.2.0. v0.1.0 has
neither function, so a call that fails because the function doesn't exist
means revision `1`. Both work before `initialize` and need no auth.
Off-chain code should refuse to build transactions for a revision it
doesn't know.

### `preview_spend`

A read-only dry run of `check_and_record_spend`. It takes the same
arguments and returns the same `SpendOutcome` type, encoded identically
(see below), so one decoder handles both. It requires no authorization,
writes nothing, emits no event and does not extend the TTL; call it with
`simulateTransaction`. Both functions run the same internal rule function
(`evaluate_spend` in `src/lib.rs`), so for the same ledger state they
return the same outcome. The result is advisory: state can change before
the signed spend lands, and preview does not check the agent's signature.

### Storage TTL

All contract state lives in instance storage. Every state-changing
function (`initialize`, `check_and_record_spend` whether it approves or
rejects, and every owner-only function) extends the instance and code TTL
to 518,400 ledgers (about 30 days at 5 s per ledger) once the remaining
TTL has dropped below 259,200 ledgers (about 15 days).

`extend_ttl` needs no authorization and changes no policy state. It tops
the TTL up to the full 518,400 ledgers. Run it from a keeper job (or by
hand) if the contract may sit idle for more than about two weeks. It fails
with `NotInitialized` before `initialize`. Read-only functions do not
extend the TTL.

## Return types

### `SpendOutcome` (from `check_and_record_spend`)

A two-variant union. Spec:

```text
union SpendOutcome {
  Approved(SpendReceipt)
  Rejected(RejectReason)
}
struct SpendReceipt { remaining_today: i128, spent_today: i128 }
```

**Approved.** From testnet tx
[`d1b87880…f04d`](https://stellar.expert/explorer/testnet/tx/d1b87880c1f4998c82ce9616442d874261a1ea769bca33603adb43893e2df04d):

CLI output:
```json
{"Approved":{"remaining_today":"9500000000","spent_today":"500000000"}}
```

ScVal:
```json
{"vec": [
  {"symbol": "Approved"},
  {"map": [
    {"key": {"symbol": "remaining_today"}, "val": {"i128": "9500000000"}},
    {"key": {"symbol": "spent_today"},     "val": {"i128": "500000000"}}
  ]}
]}
```

**Rejected.** From testnet tx
[`80a7da49…8cc0`](https://stellar.expert/explorer/testnet/tx/80a7da492f7099c91238f5335f1ef7d323d39614e77d7c664d67a4e41e548cc0).
The reason is itself a unit-variant enum, so it's a one-element vec
nested inside the outer vec:

CLI output:
```json
{"Rejected":"ExceedsPerCallMax"}
```

ScVal:
```json
{"vec": [
  {"symbol": "Rejected"},
  {"vec": [{"symbol": "ExceedsPerCallMax"}]}
]}
```

### `RejectReason`

Unit-variant union, encoded as `{"vec": [{"symbol": "<Variant>"}]}`. Listed
in spec order. The order `check_and_record_spend` *evaluates* them in is
different; see the doc comment on that function in `src/lib.rs`.

| Variant | Meaning |
|---|---|
| `KillSwitchActive` | The kill switch is on. |
| `UnknownAgent` | `agent` signed, but is not in the registered agent set. |
| `InvalidAmount` | `amount <= 0`. |
| `WrongToken` | `token` is not the policy's governed token. |
| `DestinationNotAllowed` | `destination` is not on the allowlist. |
| `ExceedsPerCallMax` | `amount > per_call_max`. |
| `ExceedsAgentDailyCap` | `agent_spent_today + amount > agent_daily_cap` (when a per-agent daily cap is set). |
| `ExceedsDailyCap` | `spent_today + amount > daily_cap`. |
| `AgentPaused` | The owner paused this agent with `set_agent_paused`. Evaluated right after `UnknownAgent`. |

### `PolicySnapshot` (from `get_policy`)

```text
struct PolicySnapshot {
  agents:       Vec<Address>
  allowlist:    Vec<AllowlistEntry>
  daily_cap:    i128
  guardian:     Option<Address>
  kill_switch:  bool
  loosen_delay_ledgers: u32
  owner:        Address
  pending_changes: Vec<PendingChange>
  per_call_max: i128
  token:        Address
}
struct AllowlistEntry { category: Symbol, destination: Address }
struct PendingChange {
  effective_at_ledger: u32
  id:                  u32
  kind:                ChangeKind
  queued_at_ledger:    u32
}
enum ChangeKind {
  DailyCap(i128)
  PerCallMax(i128)
  AddAgent(Address)
  AddAllowlistEntry(AllowlistEntry)
  LoosenDelay(u32)
}
```

`loosen_delay_ledgers`, `pending_changes` and `guardian` are new in
interface revision 3 (see [Loosening delay](#loosening-delay) and
[GUARDIAN_DESIGN.md](GUARDIAN_DESIGN.md)). `guardian` is `ScVal::Void` when
no guardian is set and an `Address` otherwise. The testnet examples below
were read before that revision and do not show the new fields.

`category` is reserved, not enforced in v0.x. The contract stores and
returns it, but no rule reads it.

Read from the testnet contract with `simulateTransaction` after the
deployment run:

CLI output:
```json
{"agents":["GCPV6J54IAAW7YKYF23KOEVGIHXEU5UH4LRCB3KTPECGXLPCDWGXLL5M"],"allowlist":[{"category":"compute","destination":"GD57XJTA237YNXWO6N3PAJKLZPIDKV77OJK7OCCFHVOZAOC6WQJ5OMDP"}],"daily_cap":"10000000000","kill_switch":false,"owner":"GD4IDHGFDQAOSFCXLXAK5FDNI5GHKLDZJEEC6Z7O5J5IMP3G5ATJ6OX4","per_call_max":"3000000000","token":"CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC"}
```

ScVal:
```json
{"map": [
  {"key": {"symbol": "agents"}, "val": {"vec": [
    {"address": "GCPV6J54IAAW7YKYF23KOEVGIHXEU5UH4LRCB3KTPECGXLPCDWGXLL5M"}
  ]}},
  {"key": {"symbol": "allowlist"}, "val": {"vec": [
    {"map": [
      {"key": {"symbol": "category"},    "val": {"symbol": "compute"}},
      {"key": {"symbol": "destination"}, "val": {"address": "GD57XJTA237YNXWO6N3PAJKLZPIDKV77OJK7OCCFHVOZAOC6WQJ5OMDP"}}
    ]}
  ]}},
  {"key": {"symbol": "daily_cap"},    "val": {"i128": "10000000000"}},
  {"key": {"symbol": "kill_switch"},  "val": {"bool": false}},
  {"key": {"symbol": "owner"},        "val": {"address": "GD4IDHGFDQAOSFCXLXAK5FDNI5GHKLDZJEEC6Z7O5J5IMP3G5ATJ6OX4"}},
  {"key": {"symbol": "per_call_max"}, "val": {"i128": "3000000000"}},
  {"key": {"symbol": "token"},        "val": {"address": "CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC"}}
]}
```

`PolicySnapshot` does **not** include a pending ownership transfer. There
is no read function for it; watch the `ownership_transfer_proposed` and
`ownership_transfer_cancelled` events instead. A proposal can be accepted
up to and including ledger `expires_at_ledger` (7 days of ledgers,
120,960, after it was made). After that `accept_ownership` fails with
`PendingOwnerExpired` and the owner has to propose again.

## Loosening delay

A stolen owner key can otherwise raise a cap or approve a new destination
instantly. With `set_loosen_delay(n)` the owner makes every change that
**loosens** the guardrails wait `n` ledgers (`n` = 0, the default, turns
the delay off and keeps the revision 2 behaviour).

| Change | Loosening (queued, waits `n` ledgers) | Tightening (immediate) |
|---|---|---|
| `update_daily_cap` | new cap above the current cap | new cap at or below it |
| `update_per_call_max` | new max above the current max | new max at or below it |
| `add_allowlist_entry`, `add_allowlist_entries` | always | n/a |
| `add_agent` | always | n/a |
| `set_loosen_delay` | new delay below the current delay | new delay at or above it |
| `remove_allowlist_entry`, `remove_agent`, `set_kill_switch` | n/a | always |

Lifecycle of a queued change:

1. The owner's call returns normally but publishes `change_queued(id,
   effective_at_ledger)` instead of the usual event, and the change shows
   up in `get_policy().pending_changes`. Argument checks (duplicate
   destination, full lists, non-positive amounts) still run at queue time.
2. From ledger `effective_at_ledger` on, **anyone** can call
   `apply_pending_change(id)`. It needs no signature, because the owner
   authorized the change when queuing it. The change then takes effect and
   publishes its usual event (`daily_cap_updated`, `agent_added`, ...)
   plus `change_applied(id)`. Before that ledger the call fails with
   `PendingChangeNotReady`.
3. The owner can call `cancel_pending_change(id)` at any time before it is
   applied, which publishes `change_cancelled(id)`.

Tightening a setting also cancels queued loosening of the same setting
(lowering the cap cancels queued cap raises; removing a destination or an
agent cancels its queued addition), publishing `change_cancelled` for
each, so an old queued change cannot undo a newer tightening.

At most 20 changes (`MAX_PENDING_CHANGES`) can be queued, and the delay
is capped at 30 days of ledgers (`MAX_LOOSEN_DELAY_LEDGERS` = 518,400).
Pending changes keep their original ids; ids are never reused.

## Ownership transfer lifecycle

```mermaid
stateDiagram-v2
    state "No pending proposal" as NoProposal
    state "Pending (accept up to expires_at_ledger)" as Pending
    state "Transfer complete" as Transferred
    [*] --> NoProposal: initialize
    NoProposal --> Pending: transfer_ownership<br/>current owner
    Pending --> Pending: transfer_ownership<br/>current owner replaces it, clock restarts
    Pending --> NoProposal: cancel_ownership_transfer<br/>current owner
    Pending --> NoProposal: expiry<br/>nobody; ledger sequence passes expires_at_ledger
    Pending --> Transferred: accept_ownership<br/>pending owner, ledger <= expires_at_ledger
```

| Transition | Function | Caller that must sign | When it can happen |
|---|---|---|---|
| Propose | `transfer_ownership` | current owner | any time |
| Replace | `transfer_ownership` | current owner | while a proposal is pending; overwrites it and restarts the expiry clock |
| Cancel | `cancel_ownership_transfer` | current owner | while a proposal is pending, including after it has expired |
| Expire | none | nobody | automatically once `ledger.sequence() > expires_at_ledger` |
| Accept | `accept_ownership` | pending owner | `ledger.sequence() <= expires_at_ledger`, otherwise `PendingOwnerExpired` |

The expiry is `OWNERSHIP_TRANSFER_EXPIRY_LEDGERS` in `src/storage.rs`:
`7 * LEDGERS_PER_DAY` = 120,960 ledgers (about 7 days at a ~5 s ledger).
`transfer_ownership` stores `expires_at_ledger = ledger.sequence() +
120,960`. Expiry is not a stored state — the proposal entry stays until it
is accepted, cancelled or replaced; nothing needs to be cleaned up, and a
stale proposal can only be claimed if `accept_ownership` runs before the
expiry ledger. The current owner keeps every owner-only privilege until
`accept_ownership` succeeds.

### `SpendStatus` (from `get_spend_status`)

```text
struct SpendStatus {
  daily_cap:       i128
  period_start:    u64    // 00:00:00 UTC of the current day, unix seconds
  remaining_today: i128
  spent_today:     i128
}
```

CLI output:
```json
{"daily_cap":"10000000000","period_start":1791417600,"remaining_today":"9500000000","spent_today":"500000000"}
```

ScVal:
```json
{"map": [
  {"key": {"symbol": "daily_cap"},       "val": {"i128": "10000000000"}},
  {"key": {"symbol": "period_start"},    "val": {"u64": "1791417600"}},
  {"key": {"symbol": "remaining_today"}, "val": {"i128": "9500000000"}},
  {"key": {"symbol": "spent_today"},     "val": {"i128": "500000000"}}
]}
```

`remaining_today` is never negative. If the owner lowers `daily_cap`
below what has already been spent today, `get_spend_status` reports
`remaining_today` as `0` (it is clamped at zero) while
`spent_today` still shows the full amount already spent. Until the next
UTC day resets the counter, both `preview_spend` and
`check_and_record_spend` reject every positive amount with
`ExceedsDailyCap`; no `spend_approved` event can carry a negative
remaining value. At the next day's start, `spent_today` is `0` and
`remaining_today` equals the current `daily_cap`.

### `AgentSpendStatus` (from `get_agent_spend_status`)

```text
struct AgentSpendStatus {
  daily_cap:       Option<i128>
  period_start:    u64    // 00:00:00 UTC of the current day, unix seconds
  remaining_today: Option<i128>
  spent_today:     i128
}
```

When the agent has no per-agent daily cap configured, `daily_cap` and
`remaining_today` are `None` (`ScVal::Void` on the wire) and only the global
`daily_cap` applies. Like `SpendStatus::remaining_today`, `remaining_today`
can be negative if the owner lowers the agent's cap below what the agent has
already spent today.

## Errors

Hard failures (the transaction fails, nothing is recorded, no event). They
surface as `Error(Contract, #N)`.

| Code | Name | Raised by |
|---|---|---|
| 1 | `AlreadyInitialized` | `initialize` |
| 2 | `NotInitialized` | any call before `initialize` |
| 3 | `NonPositiveAmount` | `initialize`, `update_daily_cap`, `set_agent_daily_cap`, `update_per_call_max` |
| 4 | `DestinationAlreadyAllowed` | `add_allowlist_entry`, `add_allowlist_entries` |
| 5 | `DestinationNotFound` | `remove_allowlist_entry` |
| 6 | `AgentAlreadyRegistered` | `add_agent` |
| 7 | `AgentNotFound` | `remove_agent`, `set_agent_daily_cap`, `clear_agent_daily_cap`, `get_agent_spend_status` |
| 8 | `CannotRemoveLastAgent` | `remove_agent` |
| 9 | `NoPendingOwner` | `accept_ownership`, `cancel_ownership_transfer` |
| 10 | `AllowlistFull` | `add_allowlist_entry` / `add_allowlist_entries` when 50 destinations are already allowlisted |
| 11 | `AgentLimitReached` | `add_agent` when 10 agents are already registered |
| 12 | `PendingOwnerExpired` | `accept_ownership` after the proposal's `expires_at_ledger` |
| 13 | `PendingChangesFull` | any loosening call that needs to queue a change while 20 are already queued |
| 14 | `PendingChangeNotFound` | `apply_pending_change`, `cancel_pending_change` |
| 15 | `PendingChangeNotReady` | `apply_pending_change` before `effective_at_ledger` |
| 16 | `LoosenDelayTooLong` | `set_loosen_delay` above 518,400 ledgers |
| 17 | `NoGuardian` | `remove_guardian`, `guardian_stop` when no guardian is set |

The limits are `MAX_ALLOWLIST_ENTRIES = 50` and `MAX_AGENTS = 10` in
`src/storage.rs`. Why they are set there, with measurements, is in
[COSTS.md](COSTS.md).

A missing `require_auth` signature is also a hard failure, but it's raised
by the Soroban host's auth framework (an `InvalidAction` host error), not
by one of the contract codes above. Don't match on it by contract code.

## Events

Every event is a `#[contractevent]` with the spec's `data_format: map`:
- **topics** = `[Symbol(<event name>), <each #[topic] field, in declaration order>]`
- **data** = `ScMap` of every non-topic field, keyed by `Symbol(field name)`
  and **sorted by key**

| Event (topic 0) | Further topics, in order | Data map keys (sorted) |
|---|---|---|
| `spend_approved` | `agent: Address`, `destination: Address` | `amount: i128`, `remaining_today: i128`, `spent_today: i128`, `token: Address` |
| `spend_rejected` | `agent: Address`, `destination: Address` | `amount: i128`, `reason: RejectReason`, `token: Address` |
| `daily_cap_updated` | none | `new_cap: i128` |
| `agent_daily_cap_updated` | `agent: Address` | `new_cap: i128` |
| `agent_daily_cap_cleared` | `agent: Address` | none (empty map) |
| `per_call_max_updated` | none | `new_max: i128` |
| `kill_switch_toggled` | none | `active: bool` |
| `allowlist_entry_added` | `destination: Address` | `category: Symbol` |
| `allowlist_entry_removed` | `destination: Address` | none (empty map) |
| `agent_added` | `agent: Address` | none (empty map) |
| `agent_removed` | `agent: Address` | none (empty map) |
| `ownership_transfer_proposed` | `current_owner: Address` | `expires_at_ledger: u32`, `pending_owner: Address` (`expires_at_ledger` new in v0.2.0) |
| `ownership_transfer_cancelled` | `current_owner: Address` | `pending_owner: Address` (new in v0.2.0) |
| `ownership_transferred` | `previous_owner: Address` | `new_owner: Address` |
| `change_queued` | `id: u32` | `effective_at_ledger: u32` (new in revision 3) |
| `change_applied` | `id: u32` | none (empty map) (new in revision 3) |
| `change_cancelled` | `id: u32` | none (empty map) (new in revision 3) |
| `loosen_delay_updated` | none | `new_delay: u32` (new in revision 3) |
| `guardian_set` | `guardian: Address` | none (empty map) (new in revision 3) |
| `guardian_removed` | `guardian: Address` | none (empty map) (new in revision 3) |
| `guardian_stopped` | `guardian: Address` | none (empty map) (new in revision 3). `kill_switch_toggled(true)` is published as well. |

Events with no data fields still carry a data value: an empty `ScMap`,
not `Void` (checked against the soroban-sdk 27 test host for
`agent_added`).

### Event examples from testnet

All from the deployment in [DEPLOYMENTS.md](DEPLOYMENTS.md), fetched with
`getEvents`.

**`spend_approved`** (ledger 5089637):
```json
"topic": [
  {"symbol": "spend_approved"},
  {"address": "GCPV6J54IAAW7YKYF23KOEVGIHXEU5UH4LRCB3KTPECGXLPCDWGXLL5M"},
  {"address": "GD57XJTA237YNXWO6N3PAJKLZPIDKV77OJK7OCCFHVOZAOC6WQJ5OMDP"}
],
"value": {"map": [
  {"key": {"symbol": "amount"},          "val": {"i128": "500000000"}},
  {"key": {"symbol": "remaining_today"}, "val": {"i128": "9500000000"}},
  {"key": {"symbol": "spent_today"},     "val": {"i128": "500000000"}},
  {"key": {"symbol": "token"},           "val": {"address": "CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC"}}
]}
```

The same event as base64 XDR, which is what `getEvents` returns when you
don't ask for JSON:
```text
topic[0] AAAADwAAAA5zcGVuZF9hcHByb3ZlZAAA
topic[1] AAAAEgAAAAAAAAAAn18nvEABb+FYLranEqZB7kp2h+LiIO1TeQRrreIdjXU=
topic[2] AAAAEgAAAAAAAAAA+/umYNb/ht7O83bwJUvL0DVX/3JV9whFPV2QOF60E9c=
value    AAAAEQAAAAEAAAAEAAAADwAAAAZhbW91bnQAAAAAAAoAAAAAAAAAAAAAAAAdzWUAAAAADwAAAA9yZW1haW5pbmdfdG9kYXkAAAAACgAAAAAAAAAAAAAAAjY+fwAAAAAPAAAAC3NwZW50X3RvZGF5AAAAAAoAAAAAAAAAAAAAAAAdzWUAAAAADwAAAAV0b2tlbgAAAAAAABIAAAAB15KLcsJwPM/q9+uf9O9NUEpVqLl5/JtFDqLIQrTRzmE=
```

**`spend_rejected`** (ledger 5089639). Note that `reason` is the enum
encoding, a one-element vec, not a bare symbol:
```json
"topic": [
  {"symbol": "spend_rejected"},
  {"address": "GCPV6J54IAAW7YKYF23KOEVGIHXEU5UH4LRCB3KTPECGXLPCDWGXLL5M"},
  {"address": "GD57XJTA237YNXWO6N3PAJKLZPIDKV77OJK7OCCFHVOZAOC6WQJ5OMDP"}
],
"value": {"map": [
  {"key": {"symbol": "amount"}, "val": {"i128": "4000000000"}},
  {"key": {"symbol": "reason"}, "val": {"vec": [{"symbol": "ExceedsPerCallMax"}]}},
  {"key": {"symbol": "token"},  "val": {"address": "CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC"}}
]}
```

**`kill_switch_toggled`** (ledger 5089641):
```json
"topic": [{"symbol": "kill_switch_toggled"}],
"value": {"map": [{"key": {"symbol": "active"}, "val": {"bool": true}}]}
```

**`allowlist_entry_added`** (ledger 5089635):
```json
"topic": [
  {"symbol": "allowlist_entry_added"},
  {"address": "GD57XJTA237YNXWO6N3PAJKLZPIDKV77OJK7OCCFHVOZAOC6WQJ5OMDP"}
],
"value": {"map": [{"key": {"symbol": "category"}, "val": {"symbol": "compute"}}]}
```

**`ownership_transfer_proposed`** (v0.2.0 contract, ledger 6074308). Note
the new `expires_at_ledger` (`u32`), which sorts before `pending_owner`:
```json
"topic": [
  {"symbol": "ownership_transfer_proposed"},
  {"address": "GD4IDHGFDQAOSFCXLXAK5FDNI5GHKLDZJEEC6Z7O5J5IMP3G5ATJ6OX4"}
],
"value": {"map": [
  {"key": {"symbol": "expires_at_ledger"}, "val": {"u32": 6195268}},
  {"key": {"symbol": "pending_owner"},     "val": {"address": "GD57XJTA237YNXWO6N3PAJKLZPIDKV77OJK7OCCFHVOZAOC6WQJ5OMDP"}}
]}
```

**`ownership_transfer_cancelled`** (v0.2.0 contract, ledger 6074309):
```json
"topic": [
  {"symbol": "ownership_transfer_cancelled"},
  {"address": "GD4IDHGFDQAOSFCXLXAK5FDNI5GHKLDZJEEC6Z7O5J5IMP3G5ATJ6OX4"}
],
"value": {"map": [
  {"key": {"symbol": "pending_owner"}, "val": {"address": "GD57XJTA237YNXWO6N3PAJKLZPIDKV77OJK7OCCFHVOZAOC6WQJ5OMDP"}}
]}
```

The remaining events (`daily_cap_updated`, `per_call_max_updated`,
`allowlist_entry_removed`, `agent_added`, `agent_removed`,
`ownership_transferred`) haven't been emitted on testnet yet. Their shapes above come from the spec. A worked example of
each is tracked as a separate docs issue.

### Filtering

To get every spend decision for one agent without decoding data payloads,
filter on topics `["spend_approved" | "spend_rejected", <agent>, *]`. With
Soroban RPC `getEvents`, the topic filter for approved spends by agent
`G…` is:
```json
{"type": "contract",
 "contractIds": ["<CONTRACT_ID>"],
 "topics": [["AAAADwAAAA5zcGVuZF9hcHByb3ZlZAAA", "<agent address ScVal, base64>", "*"]]}
```

## TypeScript bindings

Frontend developers should use the generated TypeScript client instead of
encoding `ScVal` by hand. The bindings are generated from the spec embedded
in the wasm and produce a typed `Client` class with one method per contract
function and one TypeScript type per `#[contracttype]`.

### Generating

Prerequisites: stellar-cli v22+ and Node.js 18+.

```bash
# 1. Build the wasm
cargo build --target wasm32v1-none --release

# 2. Generate the bindings package
stellar contract bindings typescript \
  --wasm target/wasm32v1-none/release/bridle_contract.wasm \
  --contract-id <DEPLOYED_CONTRACT_ID> \
  --output-dir bindings \
  --overwrite
```

Replace `<DEPLOYED_CONTRACT_ID>` with the `C…` address from
[DEPLOYMENTS.md](DEPLOYMENTS.md). For a local compile-only check with no
on-chain interaction, any structurally valid contract address works.

### Verifying the output compiles

```bash
cd bindings
npm install
npx tsc --noEmit   # exits 0 on success
```

`bindings/tsconfig.json` (committed) is pre-configured for the generated
output. CI runs these three steps automatically in the `bindings` job on
every PR (see `.github/workflows/ci.yml`).

### What is generated and what is committed

| Path | Committed? | Notes |
|------|-----------|-------|
| `bindings/tsconfig.json` | **Yes** | TypeScript compiler config — source of truth for compile settings. |
| `bindings/.gitignore` | **Yes** | Excludes the generated output listed below. |
| `bindings/src/` | No | Generated TypeScript source. Regenerate from wasm. |
| `bindings/package.json` | No | Generated npm package manifest. |
| `bindings/package-lock.json` | No | Generated lockfile. |
| `bindings/node_modules/` | No | Installed dependencies. |

The wasm spec is the source of truth. Generated files are excluded from
version control so they cannot silently diverge from the deployed contract.

### Generated types

`stellar contract bindings typescript` derives one TypeScript type for
every `#[contracttype]` exported from the contract spec. For v0.2.0 these
are:

| Rust type | TypeScript type | Kind |
|---|---|---|
| `SpendOutcome` | `SpendOutcome` | discriminated union (`{ tag: "Approved", values: [SpendReceipt] } \| { tag: "Rejected", values: [RejectReason] }`) |
| `SpendReceipt` | `SpendReceipt` | object |
| `RejectReason` | `RejectReason` | string union (`"KillSwitchActive" \| "UnknownAgent" \| ...`) |
| `PolicySnapshot` | `PolicySnapshot` | object |
| `AllowlistEntry` | `AllowlistEntry` | object |
| `SpendStatus` | `SpendStatus` | object |
| `Error` | `BridleContractError` | enum of numeric error codes |

`i128` maps to `i128` from `@stellar/stellar-sdk` (a `BigInt`-backed
class). `Address` maps to `string`. `Symbol` maps to `string`. `bool` maps
to `boolean`. `u32`/`u64` map to `number` and `bigint` respectively.
