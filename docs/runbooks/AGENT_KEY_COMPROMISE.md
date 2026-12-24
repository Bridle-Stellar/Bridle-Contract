# Runbook: compromised agent key

Scope: response when an **agent key** leaks — the key the AI agent uses to
sign `check_and_record_spend` requests and, in Bridle's model, the key on
the funded wallet payments come from. For a leaked **owner** key see
[KEY_MANAGEMENT.md](../KEY_MANAGEMENT.md) (ownership transfer) — the two
roles are separate and this runbook assumes the owner key is still yours.

Read [THREAT_MODEL.md](../THREAT_MODEL.md) scenarios S2/S3 first: this
contract can revoke an agent's *approvals*, but it cannot stop the stolen
key from signing token transfers directly to the token contract. Steps 5–6
below are the parts of the response that live outside the contract.

## Why this order

1. **Snapshot first** (`get_policy`, `get_spend_status`) so the blast radius
   is on record before anything changes, and so `spent_today` is known for
   the cap math in step 4.
2. **Kill switch before removal.** `set_kill_switch true` is one
   owner-signed transaction, has no preconditions, and blocks *every*
   spend approval on the next ledger — including approvals for agents you
   are not removing. `remove_agent` can't run if the compromised key is the
   last registered agent (`CannotRemoveLastAgent`), so removal is second,
   after a replacement exists if needed.
3. **Remove the agent** to make the revocation permanent: its
   signed-but-unsubmitted authorizations then fail the membership check on
   submission, and it can't request new approvals even after the kill
   switch is turned back off.
4. **Reduce the daily cap last.** It's the durable bound on how much any
   remaining (or re-added) agent path can move per UTC day, and it's the
   one you tune once you know what happened. It can't be set to zero
   (`NonPositiveAmount`), so the kill switch stays the hard stop while you
   decide whether spending resumes.

## Steps

Setup (same aliases as [DEPLOYMENTS.md](../DEPLOYMENTS.md)):

```bash
CONTRACT_ID=<your deployed contract id>
I="stellar contract invoke --id $CONTRACT_ID --network <network>"
```

### 1. Snapshot state

```bash
$I --source <owner> -- get_policy
$I --source <owner> -- get_spend_status
```

Record `agents`, `kill_switch`, `daily_cap`, `per_call_max`, and
`spent_today`. `spent_today` is what the compromised key may already have
moved through Bridle today; it counts against any cap you set later.

### 2. Flip the kill switch

```bash
$I --source <owner> -- set_kill_switch --active true
```

Takes effect on the very next `check_and_record_spend` — every request
returns `Rejected(KillSwitchActive)` regardless of caps or allowlist.
Reversible; leave it on until the investigation in step 5 is done.

### 3. Ensure a replacement agent exists, then remove the compromised one

`remove_agent` refuses to drop the last registered agent
(`CannotRemoveLastAgent`), so check `agents` from step 1:

```bash
# Only if the compromised key is the ONLY registered agent (or you want
# a standby anyway): register its replacement first. add-then-remove
# deliberately — during the overlap both keys can request spends, which
# is safe here because the kill switch is on.
$I --source <owner> -- add_agent --agent <new_agent_address>

# Then revoke the compromised key:
$I --source <owner> -- remove_agent --agent <compromised_agent_address>
```

Verify with `get_policy`: `agents` lists only keys you intend to keep, and
`kill_switch` is still `true`.

### 4. Reduce the daily cap

```bash
$I --source <owner> -- update_daily_cap --new_cap <new_cap>
```

`new_cap` must be positive. Two useful settings:

- `<spent_today>` — freezes further approved spend until the next UTC day
  (`spent_today + amount > cap` for any positive `amount`), without relying
  on the kill switch alone.
- A small positive value — the standing bound once you decide the agent
  may spend again.

If today's spend already exceeds the new cap, `remaining_today` goes
negative (see [INTERFACE.md](../INTERFACE.md)) and every spend is rejected
until the day rolls over — nothing already approved is undone. Optionally
lower `per_call_max` too (`update_per_call_max`) so a single call can't
move the whole remaining budget.

### 5. Off-chain containment (outside this contract)

- Revoke/rotate the leaked key at the agent host and anywhere else it was
  copied; check relayer logs for uses you didn't initiate.
- The agent key is the funded wallet: sweep its balance to a wallet you
  control. `remove_agent` does **not** protect funds — a stolen key can
  sign a token transfer straight to the token contract, bypassing Bridle
  entirely (threat model S2). This is the largest residual loss and the
  reason the agent wallet should only ever hold a small float.
- Keep the kill switch on until you have decided whether and how the agent
  resumes spending; turning it off (`set_kill_switch --active false`) is a
  single owner-signed call.

## Maximum loss estimate

The contract bounds only spends that go through `check_and_record_spend`:

- **Per UTC day, at most `daily_cap`** can be approved in total (the
  per-call max bounds each request, not the sum). Already-recorded
  `spent_today` counts, so remaining headroom is
  `max(0, daily_cap - spent_today)`.
- Lowering the cap to `C` mid-day leaves at most
  `max(0, C - spent_today)` further approved spend that day.
- **Per call**, at most `per_call_max` — but N calls can still sum to the
  daily cap, so `per_call_max` alone is not the bound; `daily_cap` is.

What the contract does **not** bound: direct token transfers signed with
the stolen key. Those never touch Bridle. Worst case there is the wallet's
full balance (plus anything reachable from it). Keeping the agent wallet
lightly funded is the only mitigation — see
[KEY_MANAGEMENT.md](../KEY_MANAGEMENT.md), "Funded lightly".

So: `max_loss ≈ daily_cap` per day of exposure through the guarded path,
plus the agent wallet's entire balance through the unguarded path. Flip the
kill switch and sweep the wallet before estimating further.

## Testnet evidence

Commands below were exercised against the v0.2.0 testnet deployment
`CB37KG4IANPFXWKGP47LX5Y64P7PK6YY7IO4I6423E65ETTFRS6APTPU` (see
[DEPLOYMENTS.md](../DEPLOYMENTS.md)):

| Step | Command | Testnet transaction |
|---|---|---|
| Kill switch on | `set_kill_switch --active true` | [`dc06d1cc…9f51`](https://stellar.expert/explorer/testnet/tx/dc06d1cc51b73c90c2a5472c4019ee61966becd1934095724d2ec6652d619f51) (ledger 6074303) |
| Spend while killed | `check_and_record_spend` → `Rejected(KillSwitchActive)` | [`8fcaddc8…eaa6`](https://stellar.expert/explorer/testnet/tx/8fcaddc85376ed0bfa29b88fa8887ab10ae6c597c311037ab8eebfd42cbfeaa6) (ledger 6074304) |
| Kill switch off | `set_kill_switch --active false` | [`5be053da…9ddb`](https://stellar.expert/explorer/testnet/tx/5be053daf2430179c9c67d988c6d211c5813a481ae71984252f2b451432f9ddb) (ledger 6074306) |

`add_agent`, `remove_agent`, `update_daily_cap` and the read functions use
the identical `stellar contract invoke` invocation pattern as the rows
above; `remove_agent`'s last-agent refusal (`CannotRemoveLastAgent`) and
the cap-update semantics are covered by `cargo test` in `src/test.rs`.
Live testnet transactions for those three steps are still pending — run
them once against a throwaway deployment and append the hashes here.
