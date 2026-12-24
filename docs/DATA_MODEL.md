# On-chain data model

Every ledger key the contract uses is a variant of `DataKey` in
[`src/storage.rs`](../src/storage.rs). All of them live in **instance
storage**, so they share one ledger entry and one TTL with the contract
instance (see the module doc in `storage.rs` and
[INTERFACE.md](INTERFACE.md#storage-ttl)). There is no persistent or
temporary storage.

## Diagram

```mermaid
flowchart LR
    subgraph instance["Contract instance storage (one ledger entry)"]
        Owner["DataKey::Owner<br/>Address"]
        PendingOwner["DataKey::PendingOwner<br/>PendingOwnership (optional)"]
        Agents["DataKey::Agents<br/>Vec&lt;Address&gt;"]
        Policy["DataKey::Policy<br/>Policy"]
        Allowlist["DataKey::Allowlist<br/>Vec&lt;AllowlistEntry&gt;"]
        SpendState["DataKey::SpendState<br/>SpendState"]
    end

    OwnerCalls(["Owner calls"]) --> PendingOwner
    OwnerCalls --> Agents
    OwnerCalls --> Policy
    OwnerCalls --> Allowlist
    NewOwner(["Pending owner:<br/>accept_ownership"]) --> Owner
    NewOwner --> PendingOwner
    Spend(["Agent spend:<br/>check_and_record_spend"]) --> SpendState
```

`initialize` (signed by the owner) writes every key except `PendingOwner`
once, and is left out of the diagram to keep it readable.

## Keys

| `DataKey` | Value type | Written by | Write path |
|---|---|---|---|
| `Owner` | `Address` | `initialize`; `accept_ownership` | Owner (initialize), pending owner (accept) |
| `PendingOwner` | `PendingOwnership { new_owner: Address, expires_at_ledger: u32 }`. Absent when no transfer is pending. | Set by `transfer_ownership`; removed by `cancel_ownership_transfer` and `accept_ownership` | Owner (propose, cancel), pending owner (accept) |
| `Agents` | `Vec<Address>`, at most `MAX_AGENTS` (10) | `initialize`; `add_agent`; `remove_agent` | Owner |
| `Policy` | `Policy { token: Address, daily_cap: i128, per_call_max: i128, kill_switch: bool }` | `initialize`; `update_daily_cap`; `update_per_call_max`; `set_kill_switch` | Owner |
| `Allowlist` | `Vec<AllowlistEntry { destination: Address, category: Symbol }>`, at most `MAX_ALLOWLIST_ENTRIES` (50) | `initialize` (empty list); `add_allowlist_entry`; `remove_allowlist_entry` | Owner |
| `SpendState` | `SpendState { period_start: u64, spent_today: i128 }` | `initialize`; `check_and_record_spend` (approved spends only) | **Spend** |

## Spend calls vs owner calls

- **Spend path.** `check_and_record_spend` is the only function an agent
  calls, and `SpendState` is the only key it writes. It writes it only when
  the spend is approved; a rejected spend writes no key (it only extends
  the TTL and emits `spend_rejected`). Apart from `initialize`, no other
  function writes `SpendState`.
- **Owner calls.** `Agents`, `Policy`, `Allowlist` and the proposal and
  cancellation of `PendingOwner` are only written by functions that call
  `require_auth()` on the stored `Owner`.
- **Ownership acceptance.** `accept_ownership` is authorized by the
  pending owner, not the current owner. It writes `Owner` and removes
  `PendingOwner`.
- **No writes.** `preview_spend`, `get_policy`, `get_spend_status`,
  `version`, `supported_interface` and `extend_ttl` write no key.
  `extend_ttl` only extends the instance and code TTL.

## Defaults when a key is missing

| Key | Read with | If missing |
|---|---|---|
| `Owner` | `get_owner` | Panics with `Error::NotInitialized` |
| `PendingOwner` | `get_pending_owner` | `None` (no transfer pending) |
| `Agents` | `get_agents` | Empty `Vec` |
| `Policy` | `get_policy` | Panics with `Error::NotInitialized` |
| `Allowlist` | `get_allowlist` | Empty `Vec` |
| `SpendState` | `get_spend_state` | `period_start: 0, spent_today: 0` |

`SpendState` can describe a day that has already ended. Readers always pass
it through `policy::effective_spend_state`, which treats a stored state from
an earlier UTC day as zero spent today.
