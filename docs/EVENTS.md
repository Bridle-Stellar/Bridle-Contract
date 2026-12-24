# Event indexing guide

This page is for backend and indexer developers who need to reconstruct
"what happened and why" from Bridle's events. It covers every event the
contract emits, the exact topic and data layout, how to fetch events over
Soroban RPC, one fully decoded real example with its transaction hash, and
why rejected spends appear as events instead of failed transactions.

The authoritative wire format (ScVal encodings, XDR base64) is in
[INTERFACE.md](INTERFACE.md); the deployments referenced here are in
[DEPLOYMENTS.md](DEPLOYMENTS.md).

## How events are laid out

Every event is a `#[contractevent]` struct (defined in `src/events.rs`), so
on the wire it is:

- **topics** — `[Symbol(<event name in snake_case>), <each #[topic] field,
  in declaration order>]`
- **data** — an `ScMap` of every non-topic field, keyed by `Symbol(field
  name)`, **sorted by key**, not declaration order

Topic 0 is the event name, so `spend_approved` / `spend_rejected` can be
filtered without decoding anything. Fields marked `#[topic]` (agent,
destination, and so on) are filterable the same way. Everything else is in
the data map.

Soroban RPC's `getEvents` returns topics and values as XDR by default; pass
`"xdrFormat": "json"` to get the stellar-xdr JSON shown throughout this
page and [INTERFACE.md](INTERFACE.md). `i128` values are decimal **strings**
in JSON (e.g. `"500000000"`), `u64`/`u32` are numbers in the CLI's decoded
output, and addresses are `G…` (account) or `C…` (contract).

## All 19 events

| Event (topic 0) | Further topics, in order | Data map keys (sorted) | Emitted by |
|---|---|---|---|
| `spend_approved` | `agent: Address`, `destination: Address` | `amount: i128`, `remaining_today: i128`, `spent_today: i128`, `token: Address` | `check_and_record_spend` on approval |
| `spend_rejected` | `agent: Address`, `destination: Address` | `amount: i128`, `reason: RejectReason`, `token: Address` | `check_and_record_spend` on any policy rejection |
| `spend_referenced` | `agent: Address`, `reference: BytesN<32>` | `amount: i128`, `destination: Address`, `token: Address` | `check_and_record_spend_with_ref` on approval, after `spend_approved` |
| `agent_pause_changed` | `agent: Address` | `paused: bool` | `set_agent_paused` (only when the state changes) |
| `daily_cap_updated` | none | `new_cap: i128` | `update_daily_cap` |
| `per_call_max_updated` | none | `new_max: i128` | `update_per_call_max` |
| `kill_switch_toggled` | none | `active: bool` | `set_kill_switch` |
| `allowlist_entry_added` | `destination: Address` | `category: Symbol` | `add_allowlist_entry`, `add_allowlist_entries` |
| `allowlist_entry_removed` | `destination: Address` | none (empty map) | `remove_allowlist_entry` |
| `agent_added` | `agent: Address` | none (empty map) | `add_agent` |
| `agent_removed` | `agent: Address` | none (empty map) | `remove_agent` |
| `ownership_transfer_proposed` | `current_owner: Address` | `expires_at_ledger: u32`, `pending_owner: Address` | `transfer_ownership` |
| `ownership_transfer_cancelled` | `current_owner: Address` | `pending_owner: Address` | `cancel_ownership_transfer` |
| `ownership_transferred` | `previous_owner: Address` | `new_owner: Address` | `accept_ownership` |
| `change_queued` | `id: u32` | `effective_at_ledger: u32` | any loosening call while a loosening delay is set |
| `change_applied` | `id: u32` | none (empty map) | `apply_pending_change` |
| `change_cancelled` | `id: u32` | none (empty map) | `cancel_pending_change`, or a tightening call that makes a queued change obsolete |
| `loosen_delay_updated` | none | `new_delay: u32` | `set_loosen_delay`, `apply_pending_change` |
| `guardian_set` | `guardian: Address` | none (empty map) | `set_guardian` |
| `guardian_removed` | `guardian: Address` | none (empty map) | `remove_guardian` |
| `guardian_stopped` | `guardian: Address` | none (empty map) | `guardian_stop` (together with `kill_switch_toggled(true)`) |

Events with no data fields still carry an **empty `ScMap`** as their value,
not `Void` — check for an empty map, not for a missing value.

`spend_approved.remaining_today` is `daily_cap - spent_today` at the
moment of approval and is always non-negative. If the owner lowers the cap
below what was already spent today, no spend is approved until the next
UTC day, so no `spend_approved` event is emitted with a negative remaining
value.

The six events without a testnet example (`daily_cap_updated`,
`per_call_max_updated`, `allowlist_entry_removed`, `agent_added`,
`agent_removed`, `ownership_transferred`) have shapes that come from the
contract spec; a worked example of each is tracked separately.

## Fetching events with getEvents

Example for the v0.2.0 testnet deployment
(`CB37KG4IANPFXWKGP47LX5Y64P7PK6YY7IO4I6423E65ETTFRS6APTPU`), starting at
the ledger its wasm was uploaded in:

```bash
curl -s https://soroban-testnet.stellar.org \
  -H 'Content-Type: application/json' \
  -d '{
    "jsonrpc": "2.0",
    "id": 1,
    "method": "getEvents",
    "params": {
      "startLedger": 6074293,
      "xdrFormat": "json",
      "filters": [
        {
          "type": "contract",
          "contractIds": ["CB37KG4IANPFXWKGP47LX5Y64P7PK6YY7IO4I6423E65ETTFRS6APTPU"]
        }
      ],
      "pagination": { "limit": 50 }
    }
  }'
```

Each entry in `result.events` has `type`, `ledger`, `contractId`, `id`,
`pagingToken`, `inSuccessfulContractCall`, `txHash`, `topic` and `value`.
Indexers should page with `pagination.cursor = pagingToken` and dedupe on
`id`; order by `ledger`, then `pagingToken`.

To filter to one agent's decisions without decoding data, narrow the topic
filter (topic 0 is the event name, topic 1 the agent, topic 2 the
destination):

```json
{"type": "contract",
 "contractIds": ["<CONTRACT_ID>"],
 "topics": [["AAAADwAAAA5zcGVuZF9hcHByb3ZlZAAA", "<agent address ScVal, base64>", "*"]]}
```

The base64 constant is the `ScVal` for `Symbol("spend_approved")`; the
wildcard `"*"` matches any destination. Use the same pattern with
`spend_rejected` for declines, and pass a `startLedger`/`endLedger` range
to bound the scan.

## A real decoded example: spend_approved

From the v0.1.0 testnet deployment
(`CAICNEKY4YT7M2K56RTI47WBFAUE2KZRKHZIYPFPQWGB23DDERZJVUK5`), transaction
[`d1b87880c1f4998c82ce9616442d874261a1ea769bca33603adb43893e2df04d`](https://stellar.expert/explorer/testnet/tx/d1b87880c1f4998c82ce9616442d874261a1ea769bca33603adb43893e2df04d),
ledger **5089637**. The call was `check_and_record_spend` for 50 XLM; the
event shape is unchanged in v0.2.0 (the same spend on v0.2.0 is tx
[`5a221f19…3162`](https://stellar.expert/explorer/testnet/tx/5a221f19930af2d5c8947c283a2a2c61dae744a0dce1e68e01308851ee8d3162)).

Decoded event (`getEvents` with `"xdrFormat": "json"`):

```json
"txHash": "d1b87880c1f4998c82ce9616442d874261a1ea769bca33603adb43893e2df04d",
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

Reading it field by field (amounts are stroops, 7 decimals):

| Field | Value | Meaning |
|---|---|---|
| `topic[0]` | `Symbol("spend_approved")` | Event kind. |
| `topic[1]` | `GCPV6J54…LL5M` | The agent that signed the spend. |
| `topic[2]` | `GD57XJTA…OMDP` | The allowlisted merchant. |
| `amount` | `500000000` | 50 XLM approved. |
| `spent_today` | `500000000` | 50 XLM recorded against today (UTC). |
| `remaining_today` | `9500000000` | 950 XLM left: `10000000000 - 500000000`. |
| `token` | `CDLZFC3S…GCYSC` | Native XLM SAC (the governed token). |

The same event as raw base64 XDR (the default `getEvents` format) is
reproduced in [INTERFACE.md](INTERFACE.md#event-examples-from-testnet),
next to the request that produced it.

A typical indexer keeps a row per event: `(ledger, txHash, event, agent,
destination, token, amount, spent_today_or_reason, timestamp)`. Because
`spent_today` is included, an indexer can audit the counter without
calling `get_spend_status` at every ledger; because the agent and
destination are topics, it can build per-agent and per-merchant views
without touching the data map.

## Rejected spends are events, not reverts

A policy rejection does **not** fail the transaction. `check_and_record_spend`
returns `SpendOutcome::Rejected(reason)` and emits `spend_rejected`; the
transaction succeeds. Example: transaction
[`80a7da492f7099c91238f5335f1ef7d323d39614e77d7c664d67a4e41e548cc0`](https://stellar.expert/explorer/testnet/tx/80a7da492f7099c91238f5335f1ef7d323d39614e77d7c664d67a4e41e548cc0)
(ledger 5089639) requested 400 XLM against a 300 XLM per-call max and
produced:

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

Why it works this way: on most RPC configurations a reverted call also
discards its events, which would erase the record the decision exists to
produce. So a decline completes successfully and leaves the event above.
`reason` is the `RejectReason` enum encoding — a one-element vec, not a
bare symbol — so decode it as `reason[0]` with one of the seven variants
listed in [INTERFACE.md](INTERFACE.md#rejectreason).

Implications for indexers:

- **Every spend attempt produces exactly one event** — `spend_approved` or
  `spend_rejected` — whenever the transaction succeeded.
- **A missing event is not a rejection.** The only thing that hard-fails a
  spend is a missing `agent.require_auth()` signature, which traps with a
  host `InvalidAction` error and emits nothing. Failed transactions should
  be counted separately, not as policy declines.
- **An approval is not a payment.** The contract records approvals; the
  relayer submits the SEP-41 transfer afterwards as a separate
  transaction. A `spend_approved` with no matching token transfer means
  the budget was consumed but the merchant wasn't paid (fails safe), and
  a transfer with no `spend_approved` means the payment bypassed Bridle
  ([THREAT_MODEL.md](THREAT_MODEL.md), S1/S2). Index all three streams —
  Bridle events, token transfers, and policy-change events — to detect
  either.

## Ownership events changed in v0.2.0

`ownership_transfer_proposed` gained `expires_at_ledger` (a `u32`, sorted
before `pending_owner` in the data map) and `ownership_transfer_cancelled`
gained a `pending_owner` data field. If an indexer was written against
v0.1.0, it must be updated before pointing at the v0.2.0 contract; the
decoded examples for both are in
[INTERFACE.md](INTERFACE.md#event-examples-from-testnet).
