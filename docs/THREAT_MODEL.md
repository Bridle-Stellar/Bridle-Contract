# Threat model

Scope: the Bridle policy contract in this repository, v0.2.0. The Backend
(relayer) and Frontend appear here only where the contract's guarantees
depend on them. They have their own repositories and their own reviews.

Status: **testnet only, unaudited.** Nothing here is a claim that the
contract has been reviewed by a third party.

## 1. What Bridle is, in one paragraph

The contract stores an owner's spend policy (daily cap, per-call max,
allowlist, kill switch) and answers one question: "may this agent pay this
destination this amount of this token right now?" When it answers yes, it
also records the amount against today's total. **It never holds or moves
tokens.** The payment itself is a separate SEP-41 `transfer` that the
relayer submits afterwards. That split is the most important thing in this
document; see [section 4](#4-what-is-enforced-vs-what-is-recorded).

## 2. Actors and assets

| Actor | Holds | Trusted to |
|---|---|---|
| **Owner** | Owner key | Set policy. Everything owner-only checks `require_auth` on the stored owner address. |
| **Agent** | Agent key; the funded wallet the payments come from | Nothing beyond what policy allows. The guardrails exist because the agent may misbehave. |
| **Relayer** (Bridle Backend) | Fee-paying key; agent-signed authorization entries in transit | Ask the contract before every payment, and submit the transfer only on `Approved`. |
| **Facilitator** (if Bridle is used with a literal x402 flow) | The agent's signed payment payload | Settle the payment. It never asks this contract anything. |
| **Merchant** (allowlisted destination) | Its own address | Nothing. It receives funds. |
| **Attacker** | Any of the above keys, or none | — |
| **Guardian** (optional) | Guardian key | Stop spending, nothing else. `guardian_stop` can only turn the kill switch on; see [GUARDIAN_DESIGN.md](GUARDIAN_DESIGN.md). |
| **Keeper** (anyone) | Any funded account | Nothing. `extend_ttl` needs no auth and changes no policy. |

Assets, most valuable first:

1. The agent's token balance.
2. Policy integrity: only the owner changes caps, allowlist, agents or the
   kill switch.
3. Availability of the kill switch and other owner controls.
4. Accuracy of the spend counter and of the event history.

## 3. Dataflow and trust boundaries

```mermaid
flowchart LR
    subgraph AgentHost["Agent host (untrusted)"]
        A[Agent + agent key]
    end
    subgraph Relayer["Bridle Backend (semi-trusted)"]
        R[Relayer + fee key]
    end
    subgraph Chain["Stellar network (trusted execution)"]
        C[(Bridle contract<br/>instance storage)]
        T[(SEP-41 token contract<br/>agent balance)]
    end
    subgraph OwnerHost["Owner device"]
        O[Owner + owner key<br/>Frontend / Freighter]
    end
    M[Merchant]

    A -- "1. payment request" --> R
    R -- "2. two unsigned auth entries" --> A
    A -- "3. signed: check_and_record_spend + transfer" --> R
    R -- "4. tx: check_and_record_spend" --> C
    C -- "5. Approved / Rejected + event" --> R
    R -- "6. tx: transfer (only if Approved)" --> T
    T -- "funds" --> M
    O -- "policy txs (owner-signed)" --> C
    C -- "reads: get_policy, get_spend_status, preview_spend" --> O
```

Trust boundaries:

- **TB1, agent to relayer.** The relayer cannot forge or alter an agent's
  signed authorization entry (Soroban binds it to contract, function and
  exact arguments). The agent cannot make the relayer skip the check.
- **TB2, relayer to chain.** The contract trusts only `require_auth`
  results, never who submitted the transaction.
- **TB3, between steps 5 and 6.** The contract's decision and the transfer
  are **two separate transactions**. Nothing on-chain links them.
- **TB4, owner to chain.** Every policy change needs the stored owner's
  signature.

## 4. What is enforced vs what is recorded

| Property | Status | By whom |
|---|---|---|
| Only the owner can change policy, agents, ownership or the kill switch | **Enforced on-chain** | Contract (`owner.require_auth()` on the stored owner) |
| A spend approval is attributed to an agent that signed exactly that request | **Enforced on-chain** | Contract + Soroban auth (`agent.require_auth()`) |
| Approvals respect caps, allowlist, token, kill switch | **Enforced on-chain, for the approval decision** | Contract |
| The spend counter only moves on an approval | **Enforced on-chain** | Contract (`check_and_record_spend` is the only writer) |
| Every decision is on the public record | **Recorded on-chain** | `spend_approved` / `spend_rejected` events |
| **The token transfer only happens if approved** | **Not enforced on-chain. Relies on the relayer** | Bridle Backend submits the transfer only after `Approved` |
| The transfer matches the approved destination and amount | **Not enforced on-chain. Relies on the relayer** | Backend validates the transfer entry against the request |
| An approved spend was actually paid | **Not tracked** | If the transfer fails after approval, the counter still counts it (fails safe: budget is lost, not exceeded) |
| x402 payments settled by a facilitator obey the policy | **Not enforced** | A facilitator settles independently; Bridle is at most a gate the client consults first |

In short: **Bridle v0.x is a gate and a ledger, not a vault.** It makes a
policy decision that the owner controls and anyone can audit, but it can
only prevent a payment if every path that moves the agent's funds asks it
first. Closing that gap for real means enforcing the policy inside the
wallet itself, for example as an OpenZeppelin smart-account policy (see
[OZ_POLICY_DESIGN.md](OZ_POLICY_DESIGN.md)).

### Reentrancy and external calls (verified)

- **No external calls.** The contract code in [`src/lib.rs`](../src/lib.rs), [`src/storage.rs`](../src/storage.rs), [`src/policy.rs`](../src/policy.rs), and [`src/events.rs`](../src/events.rs) contains no cross-contract invocation (`invoke_contract` / token client / callback). It only uses Soroban host primitives (`require_auth`, instance storage, ledger reads, TTL extension, events). The governed `token` [`Address`](../src/lib.rs) is compared for policy checks only; the contract never calls it.
- **Why reentrancy is not an issue.** Because no external contract receives control, there is no reentrant path back into Bridle during `check_and_record_spend` or owner operations.
- **If an external call is added later**, the same PR must update this section and apply checks-effects-interactions: perform auth/policy checks and persist state before the call, treat the callee as able to reenter with any stale signed authorization, check the call result, add an explicit reentrancy guard for state-changing paths, and add tests for the reentrant case.

## 5. Attack scenarios

Each row assumes the attacker has exactly what the first column says.

| # | Scenario | What the attacker can do | What limits it | Outcome |
|---|---|---|---|---|
| S1 | **Compromised relayer** | Skip the check, or submit the agent-signed `transfer` entry after a `Rejected`. Choose what to ask the agent to sign. | Each agent-signed transfer entry is bound to one destination and amount, has a nonce (single use) and expires (Backend default: 60 ledgers, about 5 minutes). The relayer can't change policy or forge approvals. | **Can move funds the policy would reject**, limited to transfers the agent signed. Visible on-chain as a transfer with no matching `spend_approved` event. Not prevented by this contract. |
| S2 | **Stolen agent key** | Sign arbitrary transfers from the agent's wallet directly to the token contract, bypassing Bridle entirely. | Nothing in this contract, if the agent wallet is a plain account. Bridle-mediated spends are still capped. | **Funds at risk up to the wallet balance.** Mitigation is operational: keep the agent wallet's balance small and top it up, or put enforcement in a smart account (end of section 4). |
| S3 | **Stolen owner key** | Change every rule: raise caps, allowlist own address, add agents, turn the kill switch off, transfer ownership. | Nothing on-chain. Every change emits an event. | **Full policy control.** Detect through events; there is no recovery inside the contract. Use a hardware wallet or a multisig account as owner. |
| S4 | **Replayed authorization entry** | Resubmit an agent-signed `check_and_record_spend` (or transfer) entry. | Soroban auth entries are nonce-bound and argument-bound in the host model, so an identical signed entry is not reusable as a fresh authorization. Contract-side, a repeated identical spend request is re-evaluated against recorded state. | **Partially covered by test / host-limited.** [`repeated_same_spend_request_cannot_double_count_budget`](../src/test.rs) shows the same request cannot double-count budget (second attempt rejected; `spent_today` remains 100). Host nonce-replay rejection is not asserted here because `mock_all_auths()` does not model Soroban signature/nonces; no claim is made beyond that contract-level test. |
| S5 | **TTL expiry** (no one calls the contract for a long time) | The instance and code get archived; calls fail until restored. | Every state change extends the TTL to about 30 days once it falls below about 15. Anyone can call `extend_ttl`. Archived entries can be restored by a restore operation (paid by whoever restores). | **Mitigated in v0.2.0.** Remaining risk: more than 30 days with no calls and no keeper. Then the guardrails, including the kill switch, are unavailable until someone pays to restore. |
| S6 | **Griefing through large lists** | Make every spend expensive, or push the instance past the ledger entry size limit so every write, kill switch included, fails. | Only the owner can add entries. Since v0.2.0, at most 50 allowlist entries and 10 agents ([COSTS.md](COSTS.md)). | **Mitigated.** Worst-case instance is about 6.3 KB against a 64 KiB limit. |
| S7 | **Malicious allowlisted merchant** | Charge for nothing, or take as much as policy allows. | Per-call max, daily cap, owner can remove it or flip the kill switch. | **Loss bounded by the caps**, at most `daily_cap` per UTC day across all merchants. `category` tags are reserved and not enforced in v0.x, so they don't limit this. |
| S8 | **Stale pending ownership transfer** (proposed key leaks later) | Accept ownership. | Proposals expire after 120,960 ledgers (about 7 days) and the owner can cancel. | **Mitigated in v0.2.0.** Window is now at most about 7 days. |
| S9 | **Front-running or racing `preview_spend`** | Change state between preview and the real spend. | `preview_spend` is advisory. Only `check_and_record_spend` decides. | **No effect on enforcement.** Clients must handle a `Rejected` after an `Approved` preview. |
| S10 | **Day-boundary double spend** | Spend a full cap just before 00:00 UTC and again just after. | Nothing. It is the documented calendar-day semantics; see [DAY_ROLLOVER.md](DAY_ROLLOVER.md) for the worked timeline and cap guidance. | **Up to 2× `daily_cap` within a few minutes, by design.** A rolling window would remove this but is not implemented ([issue #81](https://github.com/Bridle-Stellar/Bridle-Contract/issues/81)). |
| S11 | **Lowering the cap below today's spend** | — | `get_spend_status` clamps `remaining_today` to `0` (it never goes negative); `preview_spend` and `check_and_record_spend` reject every positive amount with `ExceedsDailyCap` until the next UTC day. | **Fails safe.** |
| S12 | **Arithmetic overflow** (absurd caps near `i128::MAX`) | Make `spent_today + amount` overflow. | `checked_add`; an overflow is rejected as `ExceedsDailyCap`. Release builds also keep `overflow-checks = true`. | **Rejected, not trapped.** |
| S13 | **Owner key stolen, loosening delay set** | Call `update_daily_cap`, `update_per_call_max`, `add_allowlist_entry` or `add_agent` to open the budget, or `set_loosen_delay(0)` to remove the delay. | Each of these is queued and waits `loosen_delay_ledgers`; `change_queued` is published immediately. Lowering the delay is itself queued behind the current delay. Anyone holding the legitimate owner key (or a key it was rotated to) can `cancel_pending_change` or tighten. | **The attacker gains nothing for the length of the delay, and the legitimate owner has that long to react.** If the attacker also controls the legitimate owner's recovery path, nothing changes (S3). The delay is off by default (`0`), so a deployment must set it. |
| S14 | **Stolen guardian key** | Call `guardian_stop` and stop the agent. Nothing else: the guardian cannot turn the kill switch off, change a rule, or touch the guardian role. | Only the stored guardian's signature works; the function writes `kill_switch = true` and nothing else. | **Denial of service only, no funds at risk.** The owner resumes with `set_kill_switch(false)` and removes the key with `remove_guardian`. See [GUARDIAN_DESIGN.md](GUARDIAN_DESIGN.md). |

## 6. STRIDE summary

| Category | Main threat | Control | Residual risk |
|---|---|---|---|
| **S**poofing | Someone acting as owner or agent | `require_auth` on stored addresses | Stolen keys (S2, S3) |
| **T**ampering | Altering a signed request or the counter | Argument-bound auth entries; one writer for the counter | Relayer submits a transfer without a check (S1) |
| **R**epudiation | Denying a decision happened | Every decision emits an event, rejections included (rejections don't revert) | Transfers made outside Bridle leave no Bridle event |
| **I**nformation disclosure | Reading policy or spend | Public by design; there's nothing secret on-chain | Spending patterns are public |
| **D**enial of service | Archival, oversized state, blocking the kill switch | TTL extension and keeper call (S5), list bounds (S6) | 30+ days with no calls; network-wide outages |
| **E**levation of privilege | Agent or relayer gaining owner powers | Owner functions check the stored owner; two-step, expiring ownership transfer | Stolen owner key (S3) |

## 7. What the contract does **not** protect against

- Payments that never call it: direct transfers signed by the agent key,
  x402 facilitator settlement, a relayer that skips or ignores the check.
- A stolen owner key, beyond what the loosening delay buys (S13). The
  kill switch can still be turned off, and ownership transferred, at once.
- Bugs in the Backend or Frontend, in soroban-sdk, in the Soroban host or
  in the token contract.
- Merchants that take payment and don't deliver.
- Prices and value: caps are in token units, not dollars.
- Correlated spend across several Bridle deployments for the same agent.

## 8. Assumptions

- The Soroban host's authorization framework (nonces, expiration,
  argument binding) works as specified.
- The governed token is a correct SEP-41 contract.
- The relayer is honest for transfer submission (see section 4).
- Ledger close time is about 5 seconds, so ledger-based periods map to
  wall-clock time as documented. The testnet config read on 2026-12-04
  had `ledger_target_close_time_milliseconds = 5000`.
- The owner key is stored safely.

## 9. Review triggers

Update this document whenever a function signature, a storage layout, the
relayer's payment flow, or the deployment changes.
