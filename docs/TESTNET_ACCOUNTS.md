# Testnet accounts and faucet walkthrough

The CLI docs ([COOKBOOK.md](COOKBOOK.md), the README) need three funded
testnet identities: an **owner**, an **agent** and a **merchant**.

> **Warning: these keys are throwaway.** `stellar keys generate` stores the
> secret key unencrypted in your local config. Use these identities on
> testnet only. **Never reuse them, or any key you create for a tutorial, on
> mainnet**, and never paste a real mainnet secret key into these commands.
> Testnet is reset periodically, so anything on it can disappear.

## 1. Add the testnet network

```bash
stellar network add testnet \
  --rpc-url https://soroban-testnet.stellar.org \
  --network-passphrase "Test SDF Network ; September 2015"
```

## 2. Create and fund the identities

`--fund` asks Friendbot (the testnet faucet) to create and fund the account.

```bash
stellar keys generate owner    --network testnet --fund
stellar keys generate agent    --network testnet --fund
stellar keys generate merchant --network testnet --fund
```

## 3. Verify

```bash
stellar keys ls                      # owner, agent, merchant
stellar keys address owner           # G... public address
stellar keys address agent
stellar keys address merchant
```

Paste an address into
`https://stellar.expert/explorer/testnet/account/<ADDRESS>` to confirm it
exists and holds testnet XLM.

If `--fund` fails (Friendbot is occasionally rate-limited), fund an existing
identity later with:

```bash
stellar keys fund owner --network testnet
```

Next: follow the [first-10-minutes tutorial](../README.md#your-first-10-minutes-with-soroban),
then the [CLI cookbook](COOKBOOK.md).
