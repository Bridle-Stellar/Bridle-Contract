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

### Rolling-window spend overhead

Measured with the same release-wasm cost harness on 2026-12-27 (the
additional `rolling spend` row is emitted by `src/cost_report.rs`):

| allowlist | agents | call | instructions | mem bytes | write bytes | fee (stroops) |
|---|---|---|---:|---:|---:|---:|
| 1 | 1 | rolling spend | 1,218,321 | 1,298,868 | 1,368 | 2,608,579 |
| 10 | 5 | rolling spend | 1,428,825 | 1,329,610 | 2,704 | 2,609,869 |
| 25 | 5 | rolling spend | 1,757,742 | 1,369,540 | 4,264 | 2,611,432 |
| **50** | **10** | **rolling spend (worst case allowed)** | **2,321,358** | **1,444,570** | **7,364** | **2,614,475** |

### Without limits (measured on commit `d82e94a`, before the bounds)

These rows justify the limit; they can no longer be reproduced on the
bounded code.

| allowlist | agents | call | instructions | mem bytes | write bytes |
|---|---|---|---|---|---|
| 100 | 10 | spend | 2,957,146 | 1,538,928 | 11,452 |
| 200 | 20 | spend | 5,175,470 | 1,819,408 | 22,252 |
| 400 | 20 | spend | 9,580,362 | 2,365,408 | 43,052 |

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
