# Reading a Bridle transaction on stellar.expert

You can verify what the contract did without writing code. This guide uses
a real v0.2.0 testnet transaction from [DEPLOYMENTS.md](DEPLOYMENTS.md):
step 5, `check_and_record_spend` for 50 XLM.

Transaction hash:
`5a221f19930af2d5c8947c283a2a2c61dae744a0dce1e68e01308851ee8d3162`

Open
[stellar.expert/explorer/testnet/tx/5a221f19…3162](https://stellar.expert/explorer/testnet/tx/5a221f19930af2d5c8947c283a2a2c61dae744a0dce1e68e01308851ee8d3162).
(Testnet is reset periodically; if the page is empty, see the note in
DEPLOYMENTS.md.)

## The invocation

The transaction has one *Invoke Host Function* operation. Look for:

- **Contract**: `CB37KG4I…PTPU`, the v0.2.0 Bridle contract.
- **Function**: `check_and_record_spend`.
- **Arguments**: `agent` (the agent's `G…` address), `destination` (the
  merchant), `token` (the native XLM contract) and `amount`
  (`500000000` stroops = 50 XLM).
- **Source account**: the agent. The agent signs this call.

## The auth entries

Under the operation's authorization section, the entry shows that the
**agent** authorized this exact invocation (`check_and_record_spend` with
those arguments). That is the contract's `agent.require_auth()`. A spend
without the agent's signature fails here.

## The event

The event appears in the transaction's **Events** (contract events)
section, not in the operation arguments. For this transaction you should see
one `spend_approved` event emitted by the Bridle contract:

- topics: `spend_approved`, the agent address, the destination address
- data: `token`, `amount` = `500000000`, `spent_today` = `500000000`,
  `remaining_today` = `9500000000`

A rejected spend (for example step 6, `ExceedsPerCallMax`) emits
`spend_rejected` with a `reason` instead, and the transaction still
succeeds. See [EVENTS.md](EVENTS.md) for the full event list.

## The result

The return value is `Approved`, with spent 50 / remaining 950 (units), which
matches the preview in DEPLOYMENTS.md. Note that Bridle only authorizes: no
token moves in this transaction.
