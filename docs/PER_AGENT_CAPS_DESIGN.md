# Design: per-agent spending caps

Status: **design only, not implemented.** Issue: [#83](https://github.com/Bridle-Stellar/Bridle-Contract/issues/83).
No contract code or wire interface changes are part of this design PR.

## Why

Today `Policy.daily_cap` and `Policy.per_call_max` apply to every registered
agent. An owner with several agents may want one agent to have a small
limit and another to have a larger one, while keeping an overall ceiling on
the wallet. This design adds optional per-agent caps on top of the global
caps.

## 1. What stays global

The contract still has one policy and one owner. Only the two caps and the
daily counter become per-agent (optionally).

| Item | Scope | Why it stays global |
|---|---|---|
| Owner, pending owner, ownership transfer | Global | One contract has one owner; agents never control policy. |
| `token` | Global | One policy is denominated in one SEP-41 token. |
| Kill switch | Global | The owner needs one switch that stops every agent immediately. |
| Allowlist (destinations and `category`) | Global | Same approved merchants for every agent; per-agent allowlists are out of scope. |
| Agent set and `MAX_AGENTS` = 10 | Global | Membership, ordering and the list bound are unchanged. |
| `Policy.daily_cap` | Global | Outer daily ceiling across all agents combined. |
| `Policy.per_call_max` | Global | Outer per-call ceiling; no single call can exceed it, whichever agent signs. |
| UTC day boundary | Global | All counters roll over at 00:00:00 UTC on the same schedule. |
| TTL and `extend_ttl` | Global | All state remains in the single instance entry. |

Per-agent state is only:

- an optional daily cap for that agent;
- an optional per-call max for that agent;
- that agent's approved spend total for the current UTC day.

The global caps always win. If a per-agent cap is not set, the agent
inherits the global cap. If it is set, the effective cap is
`min(global_cap, agent_cap)`. A per-agent cap can never raise an agent
above the global ceiling.

## 2. Data model and storage layout

All state stays in **instance storage**. The agent set is already bounded by
`MAX_AGENTS` = 10, and section 5 shows that a worst-case instance with 10
full per-agent entries is about 8.3 KB against the 64 KiB network entry
limit. A separate persistent entry per agent was rejected because each
entry would need its own TTL bump and restoration path, and a keeper would
have to extend up to 10 extra entries instead of one instance entry.

Existing keys are unchanged:

- `Owner`, `PendingOwner`, `Agents`, `Policy`, `Allowlist`, `SpendState`.

One new key is added:

- `DataKey::AgentStates`: `Map<Address, AgentState>`, stored in the instance.

```rust
#[contracttype]
#[derive(Clone)]
pub struct AgentState {
    /// `Some(cap)` overrides the global daily cap; `None` inherits it.
    pub daily_cap: Option<i128>,
    /// `Some(max)` overrides the global per-call max; `None` inherits it.
    pub per_call_max: Option<i128>,
    /// 00:00:00 UTC of the day `spent_today` belongs to. Carried per agent
    /// so a UTC rollover is lazy and does not need to clear the caps map.
    pub period_start: u64,
    /// Approved spend by this agent during `period_start`'s UTC day.
    pub spent_today: i128,
}
```

`Option<i128>` is supported by `#[contracttype]` in soroban-sdk 27.0.6 and
encodes as `Void` for `None` and `i128` for `Some`. The prototype compiled
with it.

Storage rules:

- An agent with no overrides and no approved spend has **no map entry**.
  Missing entry means "inherit global caps, spent = 0 today".
- `initialize` does not create per-agent entries. The first agent inherits
  the global caps, so existing single-agent behaviour is unchanged.
- `add_agent` does not create an entry. A new agent inherits the global
  caps until the owner sets an override or it has an approved spend.
- `remove_agent` deletes that agent's `AgentState` entry. Re-adding the same
  address later starts it again with inherited caps and zero per-agent
  spend. The global `SpendState.spent_today` is not changed by removal.
- The map holds at most one entry per registered agent, so at most 10
  entries. Unregistered addresses are never present.
- `set_agent_caps` with both fields `None` clears both overrides. If the
  agent has no spend today it removes the entry; otherwise it keeps the
  entry with `spent_today` intact so today's counter is not lost.

### 2.1 New and changed public reads

- `get_policy()` returns `PolicySnapshot` with one new field:
  `agent_states: Map<Address, AgentState>`. A dashboard gets the global
  policy and every override/current-day agent state in one read.
- New `get_agent_spend_status(agent) -> AgentSpendStatus`:

```rust
#[contracttype]
#[derive(Clone)]
pub struct AgentSpendStatus {
    pub period_start: u64,
    pub spent_today: i128,
    pub remaining_today: i128,
    pub daily_cap: i128,      // effective cap after min(global, override)
    pub per_call_max: i128,   // effective max after min(global, override)
}
```

  `remaining_today` can be negative if a cap was lowered below the agent's
  spend today, the same fail-safe behaviour as the global
  `get_spend_status`. An address that is not registered reports zero spend
  and the effective global caps.
- `get_spend_status()` continues to report the **global** day total and
  global caps. Its signature does not change.

### 2.2 New owner functions

Both are owner-only and call `storage::bump` like every other policy
update.

- `set_agent_caps(agent, daily_cap: Option<i128>, per_call_max: Option<i128>)`
  sets or clears overrides for one registered agent. `Some(v)` sets an
  override and requires `v > 0`; `None` clears that override and inherits
  the global value. Calling with both `None` clears both overrides. Emits
  `agent_caps_updated(agent)` with data fields `daily_cap` and
  `per_call_max` (the new optional values).
- `remove_agent_caps(agent)` clears both overrides explicitly. Emits
  `agent_caps_removed(agent)` with an empty data map.

Values above the current global cap are allowed. The effective cap is
still `min(global, override)`, so they do nothing while the global cap is
lower. This avoids rejecting a global cap decrease just because one agent's
stored override is higher, and avoids silently rewriting stored values when
the global cap changes.

### 2.3 New errors

Hard failures (transaction fails, nothing recorded, no event):

| Code | Name | Raised by | Cause |
|---|---|---|---|
| 13 | `AgentCapNotFound` | `remove_agent_caps` | The agent has no `daily_cap` or `per_call_max` override to remove. |

Existing hard errors reused:

- `AgentNotFound` (7): `set_agent_caps` / `remove_agent_caps` on an address
  that is not registered.
- `NonPositiveAmount` (3): any `Some` cap or max argument is `<= 0`.
- `NotInitialized` (2): any call before `initialize`.

Policy declines stay non-reverting `SpendOutcome::Rejected`. Two new
`RejectReason` variants are appended to the enum so existing variant order
is preserved:

| New variant | Meaning |
|---|---|
| `ExceedsAgentPerCallMax` | `amount > effective per-call max` for this agent. |
| `ExceedsAgentDailyCap` | `agent_spent_today + amount > effective daily cap` for this agent (or the per-agent sum overflows `i128`). |

Existing `ExceedsPerCallMax` and `ExceedsDailyCap` keep their meaning for
the global ceilings. A new `spend_approved` receipt and event add
`agent_spent_today` and `agent_remaining_today`; the existing
`spent_today` / `remaining_today` fields remain global so existing decoders
still read what they read today.

### 2.4 Events

New events follow the existing `#[contractevent]` shape:

| Event topic | Topics | Data keys |
|---|---|---|
| `agent_caps_updated` | `agent: Address` | `daily_cap: Option<i128>`, `per_call_max: Option<i128>` |
| `agent_caps_removed` | `agent: Address` | none (empty map) |
| `spend_approved` (changed) | `agent: Address`, `destination: Address` | adds `agent_spent_today: i128`, `agent_remaining_today: i128` |

## 3. Interaction with the global cap

For a spend of `amount` by `agent`:

1. `global_daily = Policy.daily_cap`
2. `global_per_call = Policy.per_call_max`
3. `agent_daily = min(global_daily, AgentState.daily_cap if Some else global_daily)`
4. `agent_per_call = min(global_per_call, AgentState.per_call_max if Some else global_per_call)`
5. `global_spent_after = SpendState.spent_today + amount`
6. `agent_spent_after = AgentState.spent_today + amount` (or `amount` if the
   stored `AgentState.period_start` is an earlier day)

Checks run in this order, first failure wins. The first six are unchanged:

1. `InvalidAmount` — `amount <= 0`
2. `UnknownAgent` — `agent` is not in `Agents`
3. `KillSwitchActive` — `Policy.kill_switch` is true
4. `WrongToken` — `token` is not `Policy.token`
5. `DestinationNotAllowed` — `destination` is not on the allowlist
6. `ExceedsPerCallMax` — `amount > global_per_call`
7. `ExceedsAgentPerCallMax` — `amount > agent_per_call`
8. `ExceedsDailyCap` — `global_spent_after > global_daily` (including
   overflow of the global sum)
9. `ExceedsAgentDailyCap` — `agent_spent_after > agent_daily` (including
   overflow of the per-agent sum)

Because the effective per-agent caps are never higher than the global
caps, the global check fires first when both would reject. An override
above the global cap therefore reports the existing global reason, not a
new agent reason.

On approval, `check_and_record_spend` updates both counters in the same
transaction: the global `SpendState` and that agent's `AgentState`. No
other function writes either counter. `preview_spend` runs the same rule
function and returns the same outcome without writing.

### 3.1 Changing caps

- Raising or lowering `Policy.daily_cap` / `Policy.per_call_max` changes
  the effective cap for every agent that inherits it, and changes the
  global ceiling for all agents. No agent entry is rewritten.
- Lowering the global cap below an agent's stored override makes the global
  value effective immediately. Raising it later makes the stored override
  active again.
- `set_agent_caps` takes effect on the next spend. It does not reset the
  agent's `spent_today`, so a lower per-agent cap applies to spend already
  recorded today; `remaining_today` can go negative. This matches the
  fail-safe rule for the global cap (threat model S11).
- UTC day rollover is lazy per agent. If `AgentState.period_start` is an
  earlier day, the agent's effective spend today is 0 and the next approved
  spend writes today's `period_start`. The 2× midnight exposure described
  in [DAY_ROLLOVER.md](DAY_ROLLOVER.md) applies to each agent cap as well
  as the global cap.

## 4. Migration

The contract has **no upgrade function** (see
[THREAT_MODEL.md](THREAT_MODEL.md)), so this change cannot be applied to
an existing v0.2.0 contract ID. As with v0.2.0 replacing v0.1.0, shipping
this needs a new deployment and a new contract ID.

Operational migration from v0.2.0:

1. Read the current state with `get_policy()` and `get_spend_status()`
   (owner, agents, token, global caps, kill switch, allowlist, and today's
   global spend).
2. Deploy the new wasm and call `initialize(owner, first_agent, token,
   daily_cap, per_call_max)` with the same global values. The first agent
   inherits the global caps, so behaviour matches the old contract until
   overrides are set.
3. Re-add the allowlist with `add_allowlist_entries` and the remaining
   agents with `add_agent`.
4. Optionally call `set_agent_caps` for each agent that needs tighter
   limits.
5. Point the relayer at the new contract ID and stop using the old one.
   Turn the old contract's kill switch on if it must not be used during
   the overlap.

The new contract starts with `spent_today = 0` for every agent. If the
switch happens mid-day, budget already spent on the old contract is not
carried over. Migrate at 00:00 UTC, or temporarily lower the new global
and per-agent caps to the remaining budget for the rest of that day.

If a future version adds an upgrade path, the new `AgentStates` key is
additive and absent entries already mean "inherit the global caps", so
existing v0.2.0 state needs no value rewrite for the default case.

## 5. Measured cost for 10 agents

Method: the same as [COSTS.md](COSTS.md). Build the release wasm, then run
the worst-case budget test against the wasm (VM instantiation and wasm
execution included). For the per-agent case the test registers 10 agents,
fills 50 allowlist entries, sets overrides for all 10 agents, and has
every agent except the last spend once so the `AgentStates` map holds all
10 full entries. It then calls `set_agent_caps` and finally measures a
spend by the last agent to the last allowlisted destination. Both
`spend_approved` event fields and the new receipt fields from section 2
are included in the prototype.

Measured 2026-12-23 on Linux x86_64, Rust 1.100.1, soroban-sdk 27.0.6.
The prototype was not committed; only the numbers are recorded here.

| Layout | allowlist | agents | call | instructions | mem bytes | write bytes | fee (stroops) |
|---|---|---|---|---|---|---|---|
| v0.2.0 baseline | 50 | 10 | spend | 1,886,613 | 1,409,106 | 6,252 | 2,210,679 |
| **per-agent caps** | **50** | **10** | **spend** | **2,284,330** | **1,475,534** | **8,336** | **2,213,227** |

Delta for the worst case (50 allowlist, 10 agents):

| Metric | Baseline | Per-agent | Change |
|---|---|---|---|
| Instructions | 1,886,613 | 2,284,330 | +397,717 (+21.1%) |
| Mem bytes | 1,409,106 | 1,475,534 | +66,428 (+4.7%) |
| Write bytes | 6,252 | 8,336 | +2,084 (+33.3%) |
| Fee (stroops) | 2,210,679 | 2,213,227 | +2,548 (+0.12%) |

The full per-agent spend sweep:

| allowlist | agents | call | instructions | mem bytes | write bytes | fee (stroops) |
|---|---|---|---|---|---|---|
| 1 | 1 | spend | 1,005,482 | 1,285,910 | 1,044 | 2,206,100 |
| 10 | 5 | spend | 1,293,558 | 1,335,304 | 2,956 | 2,207,935 |
| 25 | 5 | spend | 1,624,730 | 1,376,254 | 4,516 | 2,209,500 |
| **50** | **10** | **spend** | **2,284,330** | **1,475,534** | **8,336** | **2,213,227** |

Worst-case owner cap update (`set_agent_caps`, rewriting a map with all 10
entries; the prototype does not emit its event, so this is a lower bound):
1,559,432 instructions, 1,462,265 mem bytes, 8,336 write bytes,
2,210,551 stroops.

Against the testnet limits recorded in [COSTS.md](COSTS.md), the worst
case uses:

- **12.7%** of the 65,536-byte contract data entry limit (8,336 bytes);
- **0.57%** of the 400,000,000 transaction instruction limit;
- **3.5%** of the 41,943,040-byte transaction memory limit.

The fee increase is about 0.1% because the fee is dominated by base
compute and the extra 2 KB of write bytes is small. The entry limit is the
reasoning limit: `MAX_AGENTS` = 10 caps the map at 10 entries and keeps the
instance around 8.3 KB, leaving ample room for future fields. If
`MAX_AGENTS` is ever raised, this measurement must be repeated before the
limit changes.

## 6. Interface changes for the implementation PR

This design PR changes no contract code, so `docs/INTERFACE.md` and
`INTERFACE_VERSION` stay as they are. The separate implementation issue
must bump `INTERFACE_VERSION` from 2 to 3 and update `docs/INTERFACE.md`,
`docs/FUNCTIONS.md`, `docs/EVENTS.md` and `README.md` for:

- new functions `set_agent_caps`, `remove_agent_caps`,
  `get_agent_spend_status`;
- new types `AgentState` (in `PolicySnapshot`) and `AgentSpendStatus`;
- new error code 13 `AgentCapNotFound`;
- new `RejectReason` variants `ExceedsAgentPerCallMax`,
  `ExceedsAgentDailyCap`;
- new events `agent_caps_updated`, `agent_caps_removed`;
- changed `SpendReceipt` and `spend_approved` fields
  (`agent_spent_today`, `agent_remaining_today`).

## 7. Out of scope

Open separate issues for any of these:

- per-agent allowlists or category spend caps;
- per-agent kill switch or per-agent governed token;
- per-agent rolling-window budgets (issues [#81](https://github.com/Bridle-Stellar/Bridle-Contract/issues/81) / [#82](https://github.com/Bridle-Stellar/Bridle-Contract/issues/82));
- carrying counters across a deployment migration;
- editing `Policy.daily_cap` atomically against all agent overrides.
