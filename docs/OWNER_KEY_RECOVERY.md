# Design: owner key recovery options

Status: **design only. No code in this change.**

## The problem

The owner key controls every policy function (caps, allowlist, agents, kill
switch, ownership transfer). If it is **lost**, the policy can never change
again: a too-low cap or a stale allowlist is permanent, and the kill switch can
no longer be flipped. If it is **stolen**, the thief can loosen everything
([THREAT_MODEL.md](THREAT_MODEL.md), stolen owner key). Recovery is about the
first case, but any recovery path is also a second way to take the key, so each
option has to be judged on both.

The existing two-step `transfer_ownership` / `accept_ownership` helps only while
the current owner key still works.

## Option A: do nothing

Document that a lost owner key is unrecoverable, and tell owners to deploy a
fresh contract and migrate (the contract holds no funds).

- **New attack surface:** none.
- **Cost of failure:** the old contract stays live with its old limits. Its
  agents can keep spending within them until someone stops the relayer. Nobody
  can flip its kill switch.
- **Fits:** a deployment where the owner is already a multisig or hardware
  wallet, and where redeploying is cheap.

## Option B: multisig owner

The owner address is a Stellar multisig account or a smart account with a
threshold. Nothing changes in Bridle: `owner.require_auth()` is satisfied by
whatever that account requires.

- **New attack surface:** none in the contract. The risk moves to how the
  multisig is configured and how its signers are stored.
- **Recovery:** the remaining signers can still reach the threshold, and the
  account can rotate signers on its own terms.
- **Limit:** every owner call needs several signatures, including the urgent
  kill switch, which is the one call that should be fast. Pair it with a
  low-privilege guardian that can only stop spending (see the guardian
  design in the related issue) rather than lowering the threshold.

## Option C: timelocked recovery address

The owner names a recovery address. The recovery address can propose a new
owner; the proposal takes effect after N ledgers unless the current owner cancels
it.

- **New attack surface:** real. A stolen recovery key becomes a second way to
  take the contract, and a stolen owner key can replace the recovery address
  unless that change is also delayed. If the owner is truly gone, nothing cancels
  a hostile proposal, so the delay is the only defence.
- **Storage and API:** a recovery address, a pending proposal with an expiry,
  and new events for set, propose, cancel and execute, plus a rule for what
  happens when the owner transfers ownership while a proposal is pending.
- **Choosing N:** long enough that an owner who is merely away can react (for
  example 7 to 30 days), short enough to be useful. Too short makes theft easy;
  too long makes recovery pointless.

## Comparison

| | A: nothing | B: multisig owner | C: timelocked recovery |
|---|---|---|---|
| Code change in Bridle | none | none | storage, 4 functions, events |
| New way to lose the contract | none | none in the contract | stolen or malicious recovery key |
| Recovers a lost key | no | yes, if threshold survives | yes, after the delay |
| Slows the urgent kill switch | no | yes, unless guardian is added | no |
| Audit surface | none | none | new state machine |

## Recommendation

Recommend **B, with a guardian for the kill switch**, and **A as the documented
floor**. B adds no contract code and no new takeover path, which matters because
this contract's job is to be hard to take over. Add C only if an owner cannot
run a multisig and accepts the extra surface, and then only with the recovery
address change itself delayed. This is a recommendation, not a decision: the
maintainer owns that call.

Not covered here: the OpenZeppelin smart-account route
([OZ_POLICY_DESIGN.md](OZ_POLICY_DESIGN.md)), where the owner becomes the smart
account's admin rule and B comes for free.
