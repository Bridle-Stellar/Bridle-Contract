# Panic paths (v0.2.0)

Scope: `src/` reviewed against contract error codes in [`src/errors.rs`](../src/errors.rs).

Commands used:

```sh
rg -n "panic!|unwrap|expect|assert!" src
rg -n "\.remove\(|\[[^\]]+\]" src
```

No `panic!`, `unwrap()`, `expect()`, or `assert!` appears in production contract code (`src/lib.rs`, `src/policy.rs`, `src/storage.rs`, `src/events.rs`, `src/errors.rs`). Production hard-fail paths use `panic_with_error!` (typed `Error`) or Soroban host auth traps (`require_auth`, not a Rust panic macro and not a contract `Error`).

## Production panic / trap paths

| Location | Construct | Trigger | Behavior / Error | Justified? |
|---|---|---|---|---|
| `src/lib.rs:149` | `panic_with_error!` | `initialize` called twice | `Error::AlreadyInitialized` (1) | Yes; prevents reinitialization. |
| `src/lib.rs:483`, `501`, `504`, `530`, `540`, `612`, `630`, `633` | `panic_with_error!` | Missing/duplicate/invalid owner-state transitions (allowlist/agent/ownership) | `Error::DestinationNotFound` (5), `AgentAlreadyRegistered` (6), `AgentLimitReached` (11), `CannotRemoveLastAgent` (8), `AgentNotFound` (7), `NoPendingOwner` (9), `PendingOwnerExpired` (12) | Yes; invalid owner request must trap with no state/event side effect. |
| `src/lib.rs:647` via `require_positive` (`153-154`, `389`, `407`) | `panic_with_error!` | Non-positive cap argument | `Error::NonPositiveAmount` (3) | Yes; caps must be positive. |
| `src/lib.rs:738`, `741` | `panic_with_error!` | Duplicate allowlist destination or allowlist full | `Error::DestinationAlreadyAllowed` (4), `Error::AllowlistFull` (10) | Yes; preserves allowlist invariants and bounded size. |
| `src/storage.rs:187` / `191-193` | `panic_with_error!` (`require_initialized` / `panic_with_not_initialized`) | Read/write before initialization | `Error::NotInitialized` (2) | Yes; uninitialized contract must not serve/ mutate policy state. |
| `src/storage.rs:199`, `235` | `unwrap_or_else(|| panic_with_not_initialized(env))` | Missing `Owner`/`Policy` instance key | Traps with `Error::NotInitialized` (2) | Yes; closure panics only for impossible/missing initialized state; equivalent to explicit error path. |
| `src/lib.rs:151,225,387,405,426,450,471,496,525,552,581,607,635` | `require_auth()` (host trap) | Missing/invalid authorization for owner or agent action | Host auth failure (no contract `Error` code) | Yes; required by auth model. |
| `src/lib.rs:479`, `536` | `remove(i as u32)` index operation | Remove found allowlist/agent entry | No panic on reachable path because index comes from `position()` on same Vec; `i` bounded by `MAX_ALLOWLIST_ENTRIES`/`MAX_AGENTS` (`u32`) | Yes; index is proven present. |

## Non-panicking `unwrap`/default paths (reviewed)

| Location | Construct | Why no panic |
|---|---|---|
| `src/storage.rs:224`, `246` | `unwrap_or_else(|| Vec::new(env))` | Returns empty default for missing optional collection. |
| `src/storage.rs:257` | `unwrap_or(SpendState { period_start: 0, spent_today: 0 })` | Returns zero default before first spend/day state. |

## Test-only / build-helper paths (not on-chain)

| Location | Construct | Justification |
|---|---|---|
| `src/test.rs:67,809` | `panic!(...)` | Test-only failure when an expected approval is not returned. |
| `src/test.rs` (other test lines) | `assert!` / `assert_eq!` | Test assertions; fail tests only. |
| `src/test.rs:679`, `1002` | `unwrap()` on known-present event/Vec item | Test-only fixture assumptions. |
| `src/test_props.rs:138,144,145,152,219,230,261` | `assert!` | Property-test invariants. |
| `src/cost_report.rs:27` | `expect(...)` reading wasm artifact | Ignored local cost-report helper; not compiled into deployed wasm behavior. |

## Review result

- Every grep hit for `panic!`, `unwrap`, `expect`, `assert!`, and index-removal operations was reviewed.
- All production panics/traps are intentional and map to `Error` codes 1-12 where applicable, or to Soroban auth traps.
- No unjustified panic path found; no code fix required.
