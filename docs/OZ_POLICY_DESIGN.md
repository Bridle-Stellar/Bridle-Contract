# Design: Bridle as an OpenZeppelin smart-account policy

Status: **design only, not implemented.** The mapping turned out to have
real gaps (section 4), so no adapter crate was written. Follow-up is an
open issue.

## Why

Today Bridle decides a spend, and the relayer then submits the transfer as
a separate transaction ([THREAT_MODEL.md](THREAT_MODEL.md), section 4). If
the agent's wallet were an OpenZeppelin smart account, Bridle's rules could
run **inside the wallet's own authorization check**. Then no transfer could
leave the wallet without passing them, whoever submits it. That would turn
the contract from a gate into actual enforcement.

## 1. What OpenZeppelin ships today (verified)

Source read: `OpenZeppelin/stellar-contracts`, `main` at commit
`1f88887cacd8b4788226db406dbee32527293858` (2026-12-04), workspace version
`0.8.0`. **Its workspace pins `soroban-sdk = "28.0.0"`** (root
`Cargo.toml`). Bridle is on soroban-sdk 27.0.6. The crates.io package
`stellar-accounts` lists versions 0.7.0 and 0.8.0; which SDK version 0.7.0
pins was **not verified**.

The trait, from `packages/accounts/src/policies/mod.rs`:

```rust
pub trait Policy {
    type AccountParams: FromVal<Env, Val>;

    fn enforce(
        e: &Env,
        context: Context,                 // soroban_sdk::auth::Context
        authenticated_signers: Vec<Signer>,
        context_rule: ContextRule,
        smart_account: Address,
    );

    fn install(
        e: &Env,
        install_params: Self::AccountParams,
        context_rule: ContextRule,
        smart_account: Address,
    );

    fn uninstall(e: &Env, context_rule: ContextRule, smart_account: Address);
}
```

How it is used:

- The smart account's `__check_auth` calls `enforce` on every policy
  attached to the matching context rule
  (`packages/accounts/src/smart_account/storage.rs`, `do_check_auth`).
- `enforce` **must panic** to deny. It runs during authorization, before
  the root invocation executes, and must call
  `smart_account.require_auth()`.
- Policies are attached with `add_policy(context_rule_id, policy,
  install_param)`, which the smart account authorizes itself.
- State is per `(smart_account, context_rule_id)`, so one policy contract
  can serve many accounts.

Relevant built-in policies:

- **`spending_limit`**: params `{ spending_limit: i128, period_ledgers: u32 }`.
  Counts every `transfer` in the authorization context against a
  **rolling window of ledgers** stored as a ring of buckets. Budget is
  consumed at authorization, even if the declared transfer never executes.
  Requires at least one authenticated signer.
- **`recipient_guard`**: an allowlist of `MuxedAddress` recipients for
  `transfer(from, to, amount)` on the token named in a
  `ContextRuleType::CallContract(token)` rule. Checks `from ==
  smart_account` and `amount > 0`.
- `simple_threshold`, `weighted_threshold`, `social_recovery`.

## 2. How Bridle's rules would map

| Bridle rule | In `enforce(context, …)` | Note |
|---|---|---|
| Governed token | Context rule `CallContract(token)`; check `contract == token` | Same pattern as `recipient_guard` |
| Allowlist | Decode `to` (`args[1]`, `MuxedAddress`) and check membership | `recipient_guard` already does this |
| Per-call max | Decode `amount` (`args[2]`), panic if over | Not in OZ today |
| Daily cap (UTC day) | Bridle's `effective_spend_state` keyed by `(smart_account, rule_id)` | OZ uses a rolling ledger window instead |
| Kill switch | Flag in policy storage; panic when set | Not in OZ today |
| Agent set | `authenticated_signers` must contain an agent signer | Agent becomes a signer on the context rule |
| Owner | The smart account itself (admin rule) | Replaces Bridle's single owner key |

## 3. Possible shapes

- **A. Thin adapter.** A new contract (e.g. `bridle-oz-policy/`)
  implementing `Policy` that calls the existing Bridle contract's rule
  function cross-contract. Keeps one rule implementation, but `enforce`
  would have to record the spend in Bridle, so Bridle would need a new
  entry point authorized by the smart account rather than the agent.
- **B. Native policy.** Port `evaluate_spend` and the day rollover into a
  policy crate on soroban-sdk 28, multi-tenant by `(account, rule)`.
  Simpler to reason about, but two copies of the rules unless they move
  into a shared no-std crate.
- **C. Compose existing OZ policies.** `recipient_guard` +
  `spending_limit` + a small new policy for per-call max and kill switch.
  The least new code, but rolling-window semantics instead of calendar
  days, and no single Bridle decision record.

## 4. Why it isn't implemented yet

1. **SDK major version.** OZ `main` is on soroban-sdk 28; Bridle is on 27.
   An adapter would either upgrade Bridle to 28 first (its own reviewed
   change) or pin an older `stellar-accounts` whose SDK version hasn't
   been verified.
2. **Rejections can't be recorded.** `enforce` must panic to deny, which
   rolls back the transaction and its events. Bridle's design records
   every rejection on-chain. Inside a smart account, rejections would only
   be visible off-chain (simulation failures), which changes what the
   dashboard can show.
3. **Budget at authorization time.** As OZ documents for
   `spending_limit`, a declared transfer that never executes still uses
   budget. Bridle's counter would need the same caveat.
4. **Tenancy.** Bridle is single-tenant (one policy per contract). A
   policy contract is expected to serve many `(account, rule)` pairs, so
   storage, limits and TTL handling need redesigning, not just wrapping.
5. **Ownership model.** The owner becomes the smart account's admin rule
   (possibly multisig). That's better, but it replaces Bridle's ownership
   functions rather than reusing them.

These are product decisions for the maintainer, not mechanical work, so
per the task rules the work stops at this document.

## 5. Suggested next step

Prototype shape **B** on a branch against soroban-sdk 28 and
`stellar-accounts` 0.8.0, with one context rule `CallContract(token)`, the
agent as the rule's signer, and Bridle's rules in `enforce`. Then measure
the cost per authorized transfer and decide between B and C.
