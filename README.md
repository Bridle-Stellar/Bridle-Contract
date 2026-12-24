# Bridle Contract

## Glossary
See the [GLOSSARY.md](docs/GLOSSARY.md) for definitions of key terms.
## Your First 10 Minutes with Soroban

If you're new to Soroban and want to see how to approve and block spends, follow this tutorial to get started quickly.

[![CI](https://github.com/Bridle-Stellar/Bridle-Contract/actions/workflows/ci.yml/badge.svg)](https://github.com/Bridle-Stellar/Bridle-Contract/actions/workflows/ci.yml)
[![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2FBridle-Stellar%2FBridle-Contract%2Fbadges%2Fcoverage.json)](https://github.com/Bridle-Stellar/Bridle-Contract/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Testnet](https://img.shields.io/badge/testnet-deployed-brightgreen.svg)](docs/DEPLOYMENTS.md)
[![Status](https://img.shields.io/badge/status-testnet%20only%2C%20unaudited-orange.svg)](docs/THREAT_MODEL.md)

> **Status: testnet only, unaudited.** Don't use it to guard real funds.
> Read the [threat model](docs/THREAT_MODEL.md) for what it does and
> doesn't protect against, and the
> [mainnet checklist](docs/MAINNET_CHECKLIST.md) for the open items before
> any mainnet deployment.

The on-chain policy layer of **Bridle**. Bridle lets a human ("the owner")
set spending guardrails for an autonomous AI agent's Stellar wallet; this
Soroban contract is the source of truth for those guardrails. A separate
off-chain relayer (not part of this repo) calls `check_and_record_spend`
before forwarding any agent payment, and must treat a rejection as a hard
stop.

Think of it as a programmable allowance: the owner sets a daily spend
cap, a per-call maximum, and a merchant allowlist; the contract decides
every spend request against them and records the result on-chain. No code
path lets the agent or the relayer change the rules or get an approval
past them.

**What it does not do:** it holds no funds and doesn't move them. The
payment is a separate token transfer that the relayer submits only after
an approval. So the policy stops a payment only if the payment path asks
this contract first. A relayer that skips the check, an x402 facilitator
that settles on its own, or a stolen agent key signing transfers directly
all bypass it. See
[what is enforced vs what is recorded](docs/THREAT_MODEL.md#4-what-is-enforced-vs-what-is-recorded).

This repo is **only** the contract. There's no UI, no relayer/backend
service, and no token custody here — see [Non-goals](#non-goals) below.

## Why Bridle

## Spend-Check Flow

```mermaid
sequenceDiagram
    participant A as Agent
    participant R as Relayer
    participant C as Contract
    participant T as Token

    A->>R: Request to spend tokens
    R->>C: Check spend authorization
    alt Approved
        C-->>R: Approval
        R->>T: Transfer tokens
    else Rejected
        C-->>R: Rejection
        R-->>A: Notify rejection
    end
```
### Your First 10 Minutes with Soroban

1. **Install stellar-cli**: Follow the instructions [here](https://developers.stellar.org/docs/tools/cli) to install the Stellar CLI.
2. **Set up your environment**: Make sure you have Rust and the necessary targets installed as per the [Contributing guidelines](CONTRIBUTING.md).
3. **Run a test spend**: Use the following command to approve a spend:
   ```bash
   stellar-cli spend approve --amount 10 --recipient <recipient_address>
   ```
   This command will approve a spend of 10 units to the specified recipient.
4. **Run a rejected spend**: To see a spend get rejected, use:
   ```bash
   stellar-cli spend reject --amount 10 --recipient <recipient_address>
   ```
   This command will attempt to reject a spend of 10 units to the specified recipient.
5. **Check the results**: After running these commands, check the output to see the results of your transactions.

Need funded testnet accounts first? See the
[testnet account and faucet walkthrough](docs/TESTNET_ACCOUNTS.md). For a
full setup recipe, see the [CLI cookbook](docs/COOKBOOK.md), and to read a
result on an explorer, see
[Reading a Bridle transaction](docs/READING_A_TRANSACTION.md).

AI agents are starting to pay for things on their own: API calls, data,
compute, often through pay-per-request protocols like x402. Giving an
agent a funded wallet is like handing someone your card with no limit.
One bad prompt, a bug, or a stolen key, and it spends until the balance
is gone. Bridle is parental controls for that wallet. The owner decides
how much the agent can spend per day and per payment, who it is allowed
to pay, and can freeze it with one switch. Those rules live on-chain in
this contract, so neither the agent nor the service relaying its payments
can quietly change them, and every decision leaves a public record.

## How Bridle differs

Other Stellar projects work on related problems, for example REAPP and
Policywright, and OpenZeppelin's smart-account policies (spending limit,
recipient guard). Bridle is narrower. It focuses on:

- **Running limits an owner understands:** a per-call max plus a daily cap
  that resets at 00:00 UTC, checked together on every request.
- **A kill switch** that blocks everything on the next call, and an
  allowlist of merchants.
- **Owner-first control:** one owner key controls every rule; agents can
  only ask, and a two-step, expiring ownership transfer protects the owner
  role.
- **A record of every decision,** rejections included, as on-chain events
  a dashboard can show.

It doesn't yet enforce the policy inside the wallet itself (see the
status note above). Doing that as an OpenZeppelin smart-account policy is
the planned next step; see the [design notes](docs/OZ_POLICY_DESIGN.md).

## How it fits together

Bridle is three repos. This one holds the rules; the other two use them.

| Part | Repo | Stack | Role |
|---|---|---|---|
| **Contract** | [Bridle-Contract](https://github.com/Bridle-Stellar/Bridle-Contract) (this repo) | Rust, Soroban | Stores the owner's policy and decides every spend request the Backend sends it. |
| **Backend** | [Bridle-Backend](https://github.com/Bridle-Stellar/Bridle-Backend) | Python | Relayer between the agent and the merchant. Asks this contract before forwarding any payment, and ships a client SDK for agents. |
| **Frontend** | [Bridle-Frontend](https://github.com/Bridle-Stellar/Bridle-Frontend) | TypeScript | Owner dashboard. Shows spend and history, and edits policy with Freighter-signed transactions. |

A spend, end to end:

```text
agent ──signs request──▶ Backend ──check_and_record_spend──▶ Contract
                            │                                   │
                            │◀──── Approved / Rejected(reason) ─┘  (+ spend_* event)
                            │
              Approved ─▶ submits the SEP-41 transfer to the merchant (a second transaction)
              Rejected ─▶ stops; the Backend does not submit the transfer
```

The check and the transfer are two transactions. The contract can't see
or stop the second one; the Backend is trusted to submit it only after
`Approved`.

The owner changes rules from the Frontend, which builds the transaction
through the Backend and has the owner sign it. Only the owner's
signature can change policy.

### Compatibility

Only cells checked against the other repos are filled in. Neither the
Backend nor the Frontend has tagged releases yet, so they are identified by
commit.

| Contract | `supported_interface()` | Backend | Frontend | Testnet contract ID |
|---|---|---|---|---|
| v0.1.0 | — (function absent = 1) | `main` at `8b39b64` (2026-12-04) references this contract | not verified | `CAICNEKY4YT7M2K56RTI47WBFAUE2KZRKHZIYPFPQWGB23DDERZJVUK5` |
| v0.2.0 | 2 | not yet updated | not yet updated | `CB37KG4IANPFXWKGP47LX5Y64P7PK6YY7IO4I6423E65ETTFRS6APTPU` |

**On-chain proof:** the contract is deployed on Stellar testnet. The
contract ID and the transaction hashes for an approved spend, an over-cap
rejection, and a kill-switch toggle are in
[docs/DEPLOYMENTS.md](docs/DEPLOYMENTS.md).

## What it enforces

- **Daily spend cap** — total spend in the governed token allowed within
  one UTC calendar day.
- **Per-call maximum** — the largest single payment allowed, independent
  of remaining daily budget.
- **Merchant allowlist** (up to 50 destinations) — spends to a
  destination not explicitly approved by the owner are rejected. Each
  entry carries a `category` tag (e.g. `compute`, `data`, `api`). The tag
  is **reserved, not enforced in v0.x**: only allowlist membership is
  checked.
- **Kill switch** — a boolean the owner can flip to instantly block every
  spend, regardless of every other setting, and flip back to resume.

All four are checked on every call to `check_and_record_spend`, which is
the *only* function that can move the daily spend counter — there is no
other code path that writes it. "Enforces" here means the contract's
decision. Whether a payment actually follows that decision depends on the
payment path, as described in the status note at the top.

## Auth model

There are two identities involved in a spend: the **relayer**, an
off-chain service that submits the Stellar transaction, and the
**agent**, the AI system whose spending is being guarded.

**Decision: the agent's own key authorizes every spend, via Soroban's
native authorization framework — not the relayer's identity.**
`check_and_record_spend` calls `agent.require_auth()`. Soroban binds a
signed authorization entry to the exact invocation it was signed for —
this contract, this function, these exact `destination`/`token`/`amount`
arguments — so a valid authorization is cryptographic proof the agent
itself requested precisely this spend. The relayer submits the
transaction and supplies that authorization entry but cannot fabricate
one, alter its arguments, or reuse it for a different spend.

This means **a compromised relayer cannot get an approval the agent never
signed off on, or one the policy forbids**, because the decision is made
here regardless of who submits the call. What the relayer *is* trusted
for: choosing which agent+destination+token+amount to ask the agent to
sign, and submitting the transfer only after an approval. A compromised
relayer can still submit a transfer that the agent signed without asking
this contract, and a stolen agent key can sign transfers directly. This
contract can't prevent either (see the
[threat model](docs/THREAT_MODEL.md), scenarios S1 and S2); it bounds
what goes through Bridle and leaves a public record of every decision.

We did not need a weaker v1 fallback here: requiring
`agent.require_auth()` is the standard, idiomatic way to authorize a
Soroban call and was no harder to implement than trusting the relayer's
identity would have been.

### Why a rejected spend doesn't revert the transaction

`check_and_record_spend` never panics or returns a contract error for a
*policy* decision (kill switch, allowlist, either cap) — a decline is a
normal, expected outcome that needs to be recorded as history, not an
exceptional failure. If it reverted instead, Soroban would roll back the
whole call and, on most RPC configurations, discard the very events this
function exists to produce. So a declined request still completes
successfully and emits a `spend_rejected` event describing why; it
returns a `SpendOutcome` enum (`Approved { .. } | Rejected(reason)`), and
**the relayer must not forward payment when it reads `Rejected`.**

The one thing that does still hard-fail the transaction is
`agent.require_auth()` itself — an invocation lacking a valid signed
authorization from the named agent traps immediately, the same as any
other unauthorized Soroban call. That's a missing signature, not a policy
decision, so it isn't reflected in `SpendOutcome`.

## Relationship to OpenZeppelin's `stellar-accounts`

OpenZeppelin's Stellar contracts ship a spending-limit *policy* module
([`stellar-accounts`](https://github.com/OpenZeppelin/stellar-contracts)),
and it was evaluated before writing this contract rather than
reimplementing spend-limit primitives from scratch. It wasn't adopted
as a dependency, for two reasons:

1. It's a plug-in for OpenZeppelin's own smart-account /
   context-rule / verifier framework (multisig, WebAuthn signers, etc.).
   Using it means adopting that whole account architecture, not just a
   spend check, for a contract that only needs a single owner and a
   small, fixed agent set.
2. Its limit is a **rolling ledger-window** total. A per-call max and a
   kill switch aren't part of it. (OpenZeppelin has since added a
   separate `recipient_guard` policy, an allowlist of transfer recipients;
   see [docs/OZ_POLICY_DESIGN.md](docs/OZ_POLICY_DESIGN.md).)

What *was* carried over from it: the pattern of tracking a running spend
total against a window and rolling it over lazily on read rather than
needing a scheduled reset (see `policy::effective_spend_state`). A future
version could go the other direction — expose Bridle's checks as a policy
plugin *for* an OpenZeppelin smart account — if multisig ownership
becomes a goal; storage was kept simple enough that this migration stays
open.

## Contract interface

The exact ScVal encoding of every return type and event, with real
examples from testnet, is in [docs/INTERFACE.md](docs/INTERFACE.md).

| Function | Caller | Effect |
|---|---|---|
| `initialize(owner, agent, token, daily_cap, per_call_max)` | owner (once) | Sets up the contract. Kill switch starts off, allowlist starts empty. |
| `check_and_record_spend(agent, destination, token, amount) -> SpendOutcome` | agent | The only function that evaluates and records a spend. |
| `preview_spend(agent, destination, token, amount) -> SpendOutcome` | anyone | Same decision as `check_and_record_spend` would make now, with no writes, events or auth. |
| `get_policy() -> PolicySnapshot` | anyone | Owner, agents, token, caps, kill switch, full allowlist. |
| `get_spend_status() -> SpendStatus` | anyone | Today's spend so far and remaining budget. |
| `version() -> String`, `supported_interface() -> u32` | anyone | Build version and interface revision, for compatibility checks. |
| `update_daily_cap(new_cap)` | owner | Changes the daily cap. |
| `update_per_call_max(new_max)` | owner | Changes the per-call max. |
| `add_allowlist_entry(destination, category)` | owner | Approves a destination (up to 50 in total). |
| `remove_allowlist_entry(destination)` | owner | Revokes a destination. |
| `add_agent(agent)` | owner | Registers an additional agent address (up to 10 in total). |
| `remove_agent(agent)` | owner | Deregisters an agent (refuses to remove the last one). |
| `set_kill_switch(active)` | owner | Instantly blocks or resumes all spending. |
| `transfer_ownership(new_owner)` | owner | Step 1 of a two-step ownership transfer. |
| `cancel_ownership_transfer()` | owner | Withdraws a pending transfer. |
| `accept_ownership()` | pending owner | Step 2 — finalizes the transfer, within 7 days of the proposal. |
| `extend_ttl()` | anyone | Keeps the contract from being archived during long idle periods (see below). |

State lives in instance storage, which Soroban archives if its TTL runs
out. Every state-changing call extends the TTL to about 30 days once it
has dropped below about 15 days, and `extend_ttl()` lets anyone (for
example a keeper job) top it up without any key. Details are in
[docs/INTERFACE.md](docs/INTERFACE.md#storage-ttl).

Every owner-only function checks `require_auth()` against the address
*currently stored* as owner, never against a caller-supplied parameter —
so holding any other key, including an agent's, can never satisfy it.
Ownership transfer is two-step (`transfer_ownership` + `accept_ownership`)
so a mistyped or unreachable new-owner address can't permanently lock out
policy control. A proposal expires after 120,960 ledgers (about 7 days) and
the owner can cancel it earlier, so a forgotten proposal can't be claimed
months later by whoever ends up holding that key.

### Events

Each is a `#[contractevent]` struct; the topic list starts with the event
name in snake_case, followed by any `#[topic]`-marked fields (bold
below), so an indexer can filter by event kind, by agent, or by
destination without decoding data payloads.

| Event (topic) | Further topics | Data fields | Emitted when |
|---|---|---|---|
| `spend_approved` | **agent**, **destination** | token, amount, spent_today, remaining_today | A spend is approved. |
| `spend_rejected` | **agent**, **destination** | token, amount, reason | A spend is rejected. |
| `daily_cap_updated` | — | new_cap | Daily cap changed. |
| `per_call_max_updated` | — | new_max | Per-call max changed. |
| `kill_switch_toggled` | — | active | Kill switch toggled. |
| `allowlist_entry_added` | **destination** | category | Destination approved. |
| `allowlist_entry_removed` | **destination** | — | Destination revoked. |
| `agent_added` | **agent** | — | Agent registered. |
| `agent_removed` | **agent** | — | Agent deregistered. |
| `ownership_transfer_proposed` | **current_owner** | pending_owner, expires_at_ledger | Ownership transfer proposed. |
| `ownership_transfer_cancelled` | **current_owner** | pending_owner | Pending transfer withdrawn. |
| `ownership_transferred` | **previous_owner** | new_owner | Ownership transfer finalized. |

For a full indexing walkthrough — fetch, filter, decode, and a real
testnet example — see [docs/EVENTS.md](docs/EVENTS.md).

## Non-goals

- No UI or dashboard (see [Bridle Frontend](https://github.com/Bridle-Stellar/Bridle-Frontend)).
  *Reason:* the contract enforces policy; presentation lives in a separate
  repo. *Revisit if:* the Frontend repo is retired.
- No relayer/backend service beyond what's needed to exercise the
  contract in tests (see [Bridle Backend](https://github.com/Bridle-Stellar/Bridle-Backend)).
  *Reason:* off-chain services have a different release and security
  surface than the contract. *Revisit if:* the Backend repo is retired.
- No token custody: this contract only *authorizes* — it never holds or
  moves tokens. The relayer performs the actual SEP-41 transfer via the
  standard Soroban token contract once `check_and_record_spend` returns
  `Approved`. *Reason:* holding funds would enlarge the attack surface of
  a policy contract. *Revisit if:* an audit concludes in-contract custody
  is needed for a feature that cannot work otherwise.
- No multi-owner or organization-hierarchy support in v1 — one owner, a
  small fixed set of agents. Storage is laid out so this could extend
  later without a breaking migration, but it isn't built now.
  *Reason:* a single owner keeps the auth model small enough to audit.
  *Revisit if:* users need shared control (for example multisig teams)
  that a multisig owner account cannot provide.

## Build & test

Requires Rust 1.84+ with the `wasm32v1-none` target (Soroban's contracts
target a frozen WASM feature set — `reference-types`/`multi-value`, which
`wasm32-unknown-unknown` enables by default on Rust 1.82+, aren't yet
supported by the Soroban environment):

```bash
rustup target add wasm32v1-none
```

Run the unit tests (native target, fast):

```bash
cargo test
```

Build the deployable wasm:

```bash
# Soroban CLI (stellar-cli) v22+ — picks the right target automatically:
stellar contract build
# equivalent plain cargo invocation:
cargo build --target wasm32v1-none --release
```

The optimized artifact lands at
`target/wasm32v1-none/release/bridle_contract.wasm`.

Build and open the API docs (every module, including private ones,
with its summary). CI builds them with warnings denied:

```bash
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --document-private-items --open
```

## Deploy to Testnet

A live testnet deployment, with every command and transaction hash, is
recorded in [docs/DEPLOYMENTS.md](docs/DEPLOYMENTS.md). To deploy your own:

```bash
# One-time: configure the testnet network and an identity.
stellar network add testnet \
  --rpc-url https://soroban-testnet.stellar.org \
  --network-passphrase "Test SDF Network ; September 2015"
stellar keys generate owner --network testnet --fund
stellar keys generate agent --network testnet --fund

# Deploy.
stellar contract deploy \
  --wasm target/wasm32v1-none/release/bridle_contract.wasm \
  --source owner \
  --network testnet
# -> prints the deployed contract's C... address; use it as CONTRACT_ID below.
```

Hitting an error? See [docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md).

## Example CLI invocations

Substitute `CONTRACT_ID`, and the token's contract id (e.g. testnet
USDC), for real values. `--source` picks whose key signs the transaction;
`require_auth()` calls inside the contract require the *named parameter*
address to also have signed — the CLI prompts for/uses the matching
identity automatically when `--source` matches, or you pass `--source`
for each signer a call needs.

```bash
# Initialize: 1_000_0000000 stroops/day cap, 300_0000000 per call (7 decimals, SEP-41 default).
stellar contract invoke --id $CONTRACT_ID --source owner --network testnet -- \
  initialize --owner owner --agent agent --token $TOKEN_ID \
  --daily_cap 10000000000 --per_call_max 3000000000

# Approve a merchant.
stellar contract invoke --id $CONTRACT_ID --source owner --network testnet -- \
  add_allowlist_entry --destination $MERCHANT_ID --category compute

# Agent requests a spend (the transaction must be signed by `agent`).
stellar contract invoke --id $CONTRACT_ID --source agent --network testnet -- \
  check_and_record_spend --agent agent --destination $MERCHANT_ID \
  --token $TOKEN_ID --amount 500000000

# Read current policy / spend status (no signer needed).
stellar contract invoke --id $CONTRACT_ID --source owner --network testnet -- get_policy
stellar contract invoke --id $CONTRACT_ID --source owner --network testnet -- get_spend_status

# Emergency stop / resume.
stellar contract invoke --id $CONTRACT_ID --source owner --network testnet -- \
  set_kill_switch --active true
stellar contract invoke --id $CONTRACT_ID --source owner --network testnet -- \
  set_kill_switch --active false

# Update caps.
stellar contract invoke --id $CONTRACT_ID --source owner --network testnet -- \
  update_daily_cap --new_cap 20000000000
stellar contract invoke --id $CONTRACT_ID --source owner --network testnet -- \
  update_per_call_max --new_max 5000000000

# Two-step ownership transfer.
stellar contract invoke --id $CONTRACT_ID --source owner --network testnet -- \
  transfer_ownership --new_owner new_owner
stellar contract invoke --id $CONTRACT_ID --source new_owner --network testnet -- \
  accept_ownership
```

## Project layout

The [documentation index](docs/README.md) lists every document in `docs/`
with a one-line description and its audience.

```
Cargo.toml
src/
  lib.rs      contract entry points + module-level design docs (read this first)
  storage.rs  ledger keys and the plain get/set accessors for each
  policy.rs   pure policy types and the calendar-day rollover helper
  errors.rs   hard-failure error codes (bad config/input, not policy declines)
  events.rs   every event this contract emits, one function per event
  test.rs     behavioral tests
  test_props.rs  seeded randomized invariant tests
  cost_report.rs worst-case resource report (ignored by default)
docs/
  README.md       index of every document below and who it is for
  INTERFACE.md    exact ScVal encoding of returns, events, errors
  THREAT_MODEL.md actors, trust boundaries, STRIDE, enforced vs recorded
  AUDIT_READINESS.md scope, invariants, limitations, Audit Bank checklist
  OZ_POLICY_DESIGN.md design notes for an OpenZeppelin smart-account policy
  DAY_ROLLOVER.md UTC day rollover, the midnight 2× timeline, cap guidance
  EVENTS.md      event topics/data for indexers, with a decoded testnet example
  KEY_MANAGEMENT.md  where owner and agent keys live, and how to rotate them
  MAINNET_CHECKLIST.md  audit, keys, monitoring, TTL keeper, runbook, caps
  DEPLOYMENTS.md  testnet deployments and their transaction hashes
  COSTS.md        measured resource costs and the list limits
  BUILD_VERIFICATION.md  how to check a deployed wasm against this source
```

## Contributing

Issues labelled
[`good first issue`](https://github.com/Bridle-Stellar/Bridle-Contract/labels/good%20first%20issue)
are a good place to start. See [CONTRIBUTING.md](CONTRIBUTING.md) for how
to build, test, and claim an issue. Report vulnerabilities privately; see
[SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE)
