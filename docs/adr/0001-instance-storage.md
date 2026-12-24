# ADR-0001: All state lives in instance storage

Status: accepted

## Context

Bridle's state is one owner, a small agent set, one policy, an allowlist
and one running spend total. All of it is small, bounded, and read on
almost every call. Soroban offers instance, persistent and temporary
storage. See the module docs in [src/storage.rs](../../src/storage.rs).

## Decision

Keep every key in instance storage. There is no per-user or
unbounded data that would need the other tiers.

## Consequences

- **Size cap.** Instance storage is one ledger entry, limited by the
  network's `contract_data_entry_size_bytes` (65,536 bytes on testnet).
  Because the allowlist and agent set live in that entry, v0.2.0 caps them
  (`MAX_ALLOWLIST_ENTRIES` = 50, `MAX_AGENTS` = 10). Measurements are in
  the [cost report](../COSTS.md).
- **TTL.** The instance has a single TTL. If it expires the contract is
  archived and the guardrails, including the kill switch, are unusable until
  someone restores it. Every state-changing call runs `bump`
  (extend to 30 days once under 15 days), and anyone can call the
  auth-free `extend_ttl`, for example from a keeper job. Extending the
  instance also extends the contract code entry.
- **Cost.** The whole entry is read on every call and rewritten on each
  approved spend, so list size drives the hot-path cost.
- **Growth.** Multi-owner or larger lists would need a different layout
  (for example persistent per-entry keys).
