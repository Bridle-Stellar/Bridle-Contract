# Design: a reference field on spends, for x402 receipts

Status: proposed. No contract code changes with this document. It is meant
to be accepted (or amended) before anyone implements it, and the
implementation should update [INTERFACE.md](INTERFACE.md) in the same PR.

## Problem

For an x402 payment the agent pays *for something*: an HTTP resource, an
API call, an invoice. Today the `spend_approved` event says who paid whom
and how much, but not what for. Anyone reconciling payments (the Bridle
Backend, a dashboard, an accountant) has to match a spend to a request
by timing and amount, which breaks when two requests cost the same.

A small **reference** recorded in the event removes the guesswork.

## Proposal

Add an optional, fixed-size reference to a spend and publish it in the
spend events.

```text
reference: BytesN<32>      (absent = no reference)
```

### Why 32 bytes, fixed

- It fits a SHA-256 digest, so the reference can be a hash of the real
  resource description instead of the description itself (see Privacy).
- A fixed size has a fixed cost: every spend event grows by exactly 32
  bytes (plus the `Option` tag), never more. A variable-length `Bytes`
  would need its own limit and a rejection path.
- The reference is **not stored**. It lives only in the event, so it adds
  nothing to the instance entry that [COSTS.md](COSTS.md) budgets.

### Entry point

`check_and_record_spend` keeps its signature, since changing it would
break every deployed relayer. A new entry point carries the reference:

```text
check_and_record_spend_with_reference(
    agent: Address, destination: Address, token: Address,
    amount: i128, reference: BytesN<32>) -> SpendOutcome
```

Both functions run the same internal `evaluate_spend`, so a reference never
changes whether a spend is approved. The agent's signed authorization
entry covers `reference` like every other argument, so a relayer cannot
attach a different reference after the agent signed.

`preview_spend` is unchanged: the reference has no effect on the decision.

### Event change

`spend_approved` and `spend_rejected` gain one data field:

| Event | New data key | Type |
|---|---|---|
| `spend_approved` | `reference` | `Option<BytesN<32>>` |
| `spend_rejected` | `reference` | `Option<BytesN<32>>` |

`reference` is `Void` for a spend made through the old function. It is a
data key, not a topic: indexers that filter on `agent` and `destination`
keep working, and a reference is not something to index across the whole
chain.

Adding a key to the data map is a wire change. Decoders that read the map
by key keep working; a decoder that checks for an exact key set will not.
That is why this needs an interface revision (see below).

### Interface impact

| Item | Change |
|---|---|
| New function | `check_and_record_spend_with_reference` |
| Changed events | `spend_approved`, `spend_rejected` (new `reference` key) |
| New errors | none |
| `PolicySnapshot` | none |
| `supported_interface` | bump by one when it ships |

## Limits

- Exactly 32 bytes. There is no way to send a shorter or longer value, so
  there is nothing to validate and no error code to add.
- All zero bytes is a valid reference; it is not treated as "none".
  Callers that have no reference use the old function.
- The contract does not check uniqueness. Two spends with the same
  reference are allowed (for example a retried request); reconciliation is
  the consumer's job.

## Privacy trade-offs

Everything in an event is public and permanent.

- **Never put the resource description (a URL, an invoice text) in the
  reference.** It would link the agent's payments to specific resources for
  anyone who reads the chain.
- A bare hash of a guessable value (a public URL) is still a **dictionary
  attack target**: anyone can hash the candidate URLs and compare. For
  resources whose identity is sensitive, derive the reference as
  `SHA-256(secret_salt || canonical_request)` with a salt only the
  Backend knows, so only the Backend can prove which request a reference
  belongs to.
- For public resources a plain hash is fine and lets any third party verify
  a receipt, which is sometimes the goal.
- A reference reused across payments links those payments to each other.
  Prefer one reference per request.
- A reference does not identify the payer or the payee beyond what the
  event already shows.

## What the Backend must do

(From the Bridle-Backend `docs/X402_DESIGN.md` flow; this repo does not
contain that file.)

- Compute the reference for each payment (agree on the canonical request
  form, hashing and salt policy) and pass it to
  `check_and_record_spend_with_reference`, inside the authorization entry
  the agent signs.
- Store `reference -> request` so the receipt can be reconstructed.
- Echo the reference in the x402 payment response so the merchant can
  match its own record.
- Read the new `reference` key from `spend_approved` / `spend_rejected` in
  the event indexer, treating `Void` as "no reference".
- Check `supported_interface()` and keep using the old function against
  contracts that report the older revision.

## What the Frontend must do

- Show the reference (shortened, copyable) next to each spend in the
  activity list, and let a user paste a reference to find the matching
  request.
- Decode `reference` as an optional field; older spends have none.
- Do not render the reference as if it were readable text.

## Alternatives considered

| Option | Why not |
|---|---|
| Add `reference` to `check_and_record_spend` | Breaks every deployed caller of a safety-critical function. |
| Variable-length `Bytes` or `String` memo | Needs a size limit and an error path, invites putting readable resource text on-chain, and event size is no longer fixed. |
| Store the reference in contract storage | Grows the instance entry on every spend and gives nothing the event does not. |
| Emit a separate `spend_referenced` event | Splits one fact across two events that a consumer must join. |

## Open questions for the maintainers

1. Should the revision with the reference ship together with the loosening
   delay and guardian changes (revision 3), or as revision 4?
2. Is 32 bytes enough for the Backend's planned receipt format, or does
   the receipt need a second field (for example a short merchant order id)?
3. Should the reference also be accepted by `preview_spend` for symmetry,
   even though it cannot change the answer?
