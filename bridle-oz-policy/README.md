# bridle-oz-policy (prototype)

A separate crate that implements OpenZeppelin's `Policy` trait
(`stellar-accounts` 0.8.0) with the part of Bridle's rules that maps directly.
It is a prototype to test whether the mapping in
[`docs/OZ_POLICY_DESIGN.md`](../docs/OZ_POLICY_DESIGN.md) is practical, not a
release.

## Sources

- Trait: <https://github.com/OpenZeppelin/stellar-contracts/blob/main/packages/accounts/src/policies/mod.rs>
  (`Policy` with `enforce`, `install`, `uninstall` and `type AccountParams`).
- Shape followed: <https://github.com/OpenZeppelin/stellar-contracts/tree/main/examples/multisig-smart-account/recipient-guard-policy>
- `ContextRule`, `ContextRuleType` and `Signer`: `packages/accounts/src/smart_account/storage.rs`.

## What it enforces

Per `(smart_account, context_rule_id)`: the rule must be `CallContract(token)`,
the call must be `transfer(from, to, amount)` with `from` equal to the smart
account and `amount > 0`, the kill switch must be off, and `amount` must not
exceed the per-call maximum.

## Gaps (honest list)

- **Not ported:** daily cap (OpenZeppelin's `spending_limit` is a rolling ledger
  window, not a UTC day), destination allowlist, and the agent set. The allowlist
  is what `recipient_guard` already does; the agent set would be the rule's signers.
- **SDK version:** this crate is on soroban-sdk 28 because `stellar-accounts`
  0.8.0 requires `^28.0.0`; the Bridle contract is on 27. So the rules are
  re-implemented here, not shared with `src/policy.rs`.
- **Rejections are not recorded.** `enforce` must panic to deny, which rolls
  back its events, so there is no `spend_rejected` equivalent.
- **Budget use at authorization time** applies to any future daily cap.
- **No admin or upgrade path** beyond `set_kill_switch`, which the smart account
  itself authorizes.
- **Not compiled or run in the environment that wrote it.** The tests below
  were written against the trait source above; run `cargo test` in this
  directory before relying on them.

## Tests

`cargo test` here runs four tests: a transfer at the per-call maximum is
admitted, one above it is refused, the kill switch refuses every transfer, and a
call that is not `transfer` is refused.
