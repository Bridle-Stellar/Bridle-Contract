# Resource costs and list limits

The allowlist and the agent set are stored inside the contract's single
instance ledger entry. That entry is read on every call and rewritten on
every approved spend, so its size drives the cost of the hot path. v0.2.0
caps both lists:

| Constant | Value | Error when exceeded |
|---|---|---|
| `MAX_ALLOWLIST_ENTRIES` | 50 | `AllowlistFull` (#10) |
| `MAX_AGENTS` | 10 | `AgentLimitReached` (#11) |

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

Measured 2026-12-04 on Windows, Rust 1.99.0.

### With the limits in place (v0.2.0 code)

| allowlist | agents | call | instructions | mem bytes | write bytes | fee (stroops) |
|---|---|---|---|---|---|---|
| 1 | 1 | spend | 757,503 | 1,261,926 | 796 | 2,205,227 |
| 1 | 1 | add | 641,431 | 1,260,464 | 900 | 2,726,918 |
| 10 | 5 | spend | 963,673 | 1,289,488 | 1,892 | 2,206,307 |
| 10 | 5 | add | 846,427 | 1,287,214 | 1,996 | 2,727,997 |
| 25 | 5 | spend | 1,295,369 | 1,330,438 | 3,452 | 2,207,872 |
| 25 | 5 | add | 1,175,082 | 1,327,264 | 3,556 | 2,729,560 |
| **50** | **10** | **spend (worst case allowed)** | **1,855,096** | **1,402,428** | **6,252** | **2,210,657** |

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
