# CLI cookbook: set up a policy from scratch

A start-to-finish recipe for a new owner on testnet. It uses the identities
from [TESTNET_ACCOUNTS.md](TESTNET_ACCOUNTS.md) (`owner`, `agent`,
`merchant`) and placeholder variables only; never put real secret keys in
commands or files. Amounts are in stroops (7 decimals), so
`10000000000` = 1,000 units.

## 1. Deploy

```bash
cargo build --target wasm32v1-none --release
CONTRACT_ID=$(stellar contract deploy \
  --wasm target/wasm32v1-none/release/bridle_contract.wasm \
  --source owner --network testnet)
echo $CONTRACT_ID
TOKEN_ID=$(stellar contract id asset --asset native --network testnet)
AGENT_ID=$(stellar keys address agent)
MERCHANT_ID=$(stellar keys address merchant)
I="stellar contract invoke --id $CONTRACT_ID --network testnet"
```

## 2. Initialize

Owner, first agent, token, daily cap (1,000 units), per-call max (300 units).

```bash
$I --source owner -- initialize --owner owner --agent agent \
  --token $TOKEN_ID --daily_cap 10000000000 --per_call_max 3000000000
```

## 3. Add an agent

`agent` was registered in `initialize`. To register another one:

```bash
stellar keys generate agent2 --network testnet --fund
$I --source owner -- add_agent --agent agent2
```

## 4. Add a merchant

```bash
$I --source owner -- add_allowlist_entry --destination $MERCHANT_ID --category compute
```

## 5. Set caps

```bash
$I --source owner -- update_daily_cap --new_cap 20000000000
$I --source owner -- update_per_call_max --new_max 5000000000
```

## 6. Verify with `get_policy`

```bash
$I --source owner -- get_policy
```

Check that the output shows your owner, the agents, the token, the new
caps (`20000000000` / `5000000000`) and the kill switch off. Then
`get_spend_status` should show `spent_today` of `0`:

```bash
$I --source owner -- get_spend_status
```

See also [DEPLOYMENTS.md](DEPLOYMENTS.md) for a real run and
[READING_A_TRANSACTION.md](READING_A_TRANSACTION.md) for reading the results
on an explorer.
