# Dependency security policy

The dependency audit runs `cargo audit --deny warnings` in CI. An advisory
may be accepted only when its impact and dependency path have been reviewed,
the reason is recorded here and in `.cargo/audit.toml`, and a maintainer
records a review date. Do not add an advisory to the ignore list without
that review.

Review accepted advisories quarterly using the
[quarterly dependency review issue template](.github/ISSUE_TEMPLATE/dependency_review.yml).
For each review, check the current RustSec advisory, affected dependency
versions and target-specific dependency path, whether a compatible fix is
available, and whether the recorded impact rationale still applies. Remove
an ignore once its reason no longer applies or a suitable upgrade is
available; assess any upgrade for compatibility and contract cost impact.
Record the outcome and new review date here and in `.cargo/audit.toml`.

## Accepted advisories

All entries below were reviewed and accepted on **2026-12-05**. These
advisories are also listed in `.cargo/audit.toml`; that file's comments
document the dependency paths and audit commands used to verify scope.

| Advisory | Affected dependency | Reason for acceptance | Last reviewed |
|---|---|---|---|
| RUSTSEC-2026-0574 | `heapless` 0.8.0 | The affected `FindMutView::pop` API is not used by the `stellar-strkey` path; that path uses only `heapless::String` and `heapless::Vec` over `u8`. | 2026-12-05 |
| RUSTSEC-2026-0575 | `heapless` 0.8.0 | The affected SPSC queue API is not used by the `stellar-strkey` path, which uses only `String` and `Vec` over `u8`. | 2026-12-05 |
| RUSTSEC-2026-0576 | `heapless` 0.8.0 | The affected `IndexMap::truncate` API is not used by the `stellar-strkey` path, which uses only `String` and `Vec` over `u8`. | 2026-12-05 |
| RUSTSEC-2026-0577 | `heapless` 0.8.0 | The affected unwinding-through-`Drop` path does not apply to `u8` elements, which have no destructor; the contract wasm is built with `panic = "abort"`. | 2026-12-05 |
| RUSTSEC-2026-0578 | `heapless` 0.8.0 | The affected `SortedLinkedList` API is not used by the `stellar-strkey` path, which uses only `String` and `Vec` over `u8`. | 2026-12-05 |
| RUSTSEC-2026-0579 | `heapless` 0.8.0 | The affected deque conversion API is not used by the `stellar-strkey` path, which uses only `String` and `Vec` over `u8`. | 2026-12-05 |
| RUSTSEC-2026-0580 | `heapless` 0.8.0 | The affected Treiber stack API is not used by the `stellar-strkey` path, which uses only `String` and `Vec` over `u8`. | 2026-12-05 |
| RUSTSEC-2026-0581 | `heapless` 0.8.0 | The affected `Deque::make_contiguous` API is not used by the `stellar-strkey` path, which uses only `String` and `Vec` over `u8`. | 2026-12-05 |
| RUSTSEC-2026-0582 | `heapless` 0.8.0 | The affected `IndexMap::insert` limit case is not used by the `stellar-strkey` path, which uses only `String` and `Vec` over `u8`. | 2026-12-05 |
| RUSTSEC-2026-0387 | `crypto-bigint` 0.5.5 | Pulled in through `soroban-env-host` for the `testutils` dev-dependency; it is absent from the contract wasm dependency graph. | 2026-12-05 |
| RUSTSEC-2026-0620 | `curve25519-dalek` 4.1.3/5.0.0 | Pulled in through `soroban-env-host` for the `testutils` dev-dependency; it is absent from the contract wasm dependency graph. | 2026-12-05 |
| RUSTSEC-2024-0436 | `paste` | Unmaintained proc-macro dependency pulled in through `soroban-env-host` for `testutils`; it is absent from the contract wasm dependency graph. | 2026-12-05 |
| RUSTSEC-2026-0543 | `chrono` | Locked behind an optional feature that no target enables; `cargo tree --target all -e all -i chrono` reports no dependency path. | 2026-12-05 |

These are reviewed exceptions, not a blanket acceptance of advisories in
the same crates. New advisories continue to fail CI unless separately
reviewed and documented.
