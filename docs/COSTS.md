# Resource costs and list limits

The allowlist and the agent set are stored inside the contract's single
instance ledger entry. That entry is read on every call and rewritten on
every approved spend, so its size drives the cost of the hot path. v0.2.0
caps both lists:

| Constant | Value | Error when exceeded |
|---|---|---|
| `MAX_ALLOWLIST_ENTRIES` | 50 | `AllowlistFull` (#10) |
| `MAX_AGENTS` | 10 | `AgentLimitReached` (#11) |

## How to read these numbers

Validators meter the work of every call to Bridle. The tables below
show three of those meters for one call:

- **Instructions**: how much computing the call needs. Even Bridle's
  worst case uses under 0.5% of what a transaction may use, so computing
  never stops a spend.
- **Mem bytes**: how much memory the call uses while it runs, also far
  below the network limit.
- **Write bytes**: how much stored data the call saves back to the
  ledger. Bridle keeps its settings and both lists in one instance entry,
  and each approved spend saves that entire entry again.

For a user, the meters decide the fee for each call and whether the call
can run at all. The `fee` column turns them into stroops. It hardly
changes between rows: a spend costs about the same with 1 allowed
destination or 50.

The list caps exist because the instance entry has a maximum size. Each
allowlist entry adds about 108 bytes. At around 600 entries the instance
entry would pass that maximum, and from then on every write would fail,
including the kill switch. At 50 destinations and 10 agents, the entry
stays below 10% of the maximum.

### Glossary

| Term | Meaning |
|---|---|
| Instruction | One unit of CPU work, as counted by the Soroban VM. |
| Mem bytes | Memory a call allocates while it runs. |
| Write bytes | Bytes of ledger data a call writes back. |
| Instance entry | The single ledger entry holding the contract's configuration, allowlist and agents. |
| Stroop | 0.0000001 XLM, the unit Stellar fees are paid in. |
| Fee | The SDK's estimate of the network fee for the call, in stroops. |

## How the numbers below were produced

```bash
cargo build --target wasm32v1-none --release
cargo test --release cost_report -- --ignored --nocapture
```

`src/cost_report.rs` registers the **release wasm** (not the native test
build), so VM instantiation and wasm execution are included. For each size
it fills the lists, then measures the worst case: a spend by the *last*
agent to the *last* allowlisted destination, so both membership scans walk
the full list. The "add" row is the owner adding one more destination (a
full duplicate scan plus an instance rewrite).

Columns come from `env.cost_estimate()` in soroban-sdk 27.0.6.
`fee` is the SDK's estimate from its hard-coded mainnet fee snapshot, so
treat it as indicative only.

Measured 2026-12-23 on Windows, Rust stable (with per-agent daily caps set on every agent).

### With the limits in place (with per-agent daily caps)

| allowlist | agents | call | instructions | mem bytes | write bytes | fee (stroops) |
|---|---|---|---|---|---|---|
| 1 | 1 | spend | 969,883 | 1,282,463 | 1,076 | 3,068,156 |
| 1 | 1 | add | 756,334 | 1,282,555 | 1,180 | 2,727,237 |
| 10 | 5 | spend | 1,183,451 | 1,314,361 | 2,412 | 3,069,448 |
| 10 | 5 | add | 966,337 | 1,313,369 | 2,516 | 2,728,525 |
| 25 | 5 | spend | 1,514,673 | 1,355,311 | 3,972 | 3,071,013 |
| 25 | 5 | add | 1,293,481 | 1,353,419 | 4,076 | 2,730,087 |
| **50** | **10** | **spend (worst case allowed)** | **2,082,276** | **1,432,721** | **7,072** | **3,074,058** |

### Without limits (measured on commit `d82e94a`, before the bounds)

These rows justify the limit; they can no longer be reproduced on the
bounded code.

| allowlist | agents | call | instructions | mem bytes | write bytes |
|---|---|---|---|---|---|
| 100 | 10 | spend | 2,957,146 | 1,538,928 | 11,452 |
| 200 | 20 | spend | 5,175,470 | 1,819,408 | 22,252 |
| 400 | 20 | spend | 9,580,362 | 2,365,408 | 43,052 |

## Regression gate

CI runs the same measurement against a committed baseline and fails when
the contract gets more expensive. The `cost regression` job in
`.github/workflows/ci.yml` builds the release wasm and runs:

```bash
cargo build --target wasm32v1-none --release
cargo test --release cost_regression -- --ignored --nocapture
```

`cost_regression` (in `src/cost_report.rs`) reads
[`cost-baseline.csv`](cost-baseline.csv), measures each row, and fails if
instructions, memory bytes or write bytes exceed the baseline by more than
the tolerance. The baseline is a plain CSV, not the tables in this file,
so nothing is scraped from prose.

- **Tolerance:** `COST_TOLERANCE_PERCENT`, default 5. In CI it comes from
  the repository variable `COST_TOLERANCE_PERCENT` when one is set. A
  small tolerance absorbs differences between compiler releases; a larger
  jump is a real change.
- **Refreshing the baseline:** after an intended change, run
  `cargo test --release cost_report -- --ignored --nocapture`, copy the
  `instructions`, `mem bytes` and `write bytes` columns into
  `docs/cost-baseline.csv` (one line per row, same order), update the
  tables above, and say why in the PR. The `fee` column is not part of the
  gate.
- **Improvements** pass. Refresh the baseline to lock them in.
- The initial baseline is the v0.2.0 measurement recorded above.

## Why 50 and 10

Network limits, read from testnet with `stellar network settings --network
testnet` on 2026-12-04:

| Setting | Value |
|---|---|
| `tx_max_instructions` | 400,000,000 |
| `tx_memory_limit` | 41,943,040 bytes |
| `contract_data_entry_size_bytes` | 65,536 bytes |
| `tx_max_write_bytes` | 132,096 bytes |

CPU is not the constraint: even 400 destinations used about 2.4% of the
instruction limit. **Entry size is.** Each allowlist entry adds about 108
bytes to the instance entry (`write bytes` grows by ~10,800 per 100
entries). Extrapolating, roughly 600 entries would push the instance past
the 65,536-byte entry limit. From then on *every* write to the contract
would fail, including `set_kill_switch` and `remove_allowlist_entry`, so
the owner could not even shrink the list to recover.

At the limits, the worst-case instance is 6,252 bytes (under 10% of the
entry limit) and a worst-case spend uses 1,855,096 instructions (under 0.5%
of the transaction limit). That leaves room for future fields, and keeps
the per-spend cost within about 0.25% of the single-entry case, measured by
the `fee` column.

Raising the limits later is a code change and needs a new deployment. If
Bridle ever needs hundreds of merchants, the allowlist should move to
per-destination persistent entries rather than a larger `Vec`.
