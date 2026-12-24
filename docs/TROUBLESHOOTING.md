# Troubleshooting common CLI errors

Each error text below was reproduced with stellar-cli against the testnet
v0.2.0 deployment in [DEPLOYMENTS.md](DEPLOYMENTS.md) (simulation only,
nothing submitted), and the fix confirmed by rerunning. `$I` is
`stellar contract invoke --id $CONTRACT_ID --network testnet`.

| # | Error text | Cause | Fix |
|---|---|---|---|
| 1 | `error: Failed to find config network for nosuchnet` | `--network` names a network that was never added. | `stellar network ls`; add it with `stellar network add testnet --rpc-url https://soroban-testnet.stellar.org --network-passphrase "Test SDF Network ; September 2015"`. |
| 2 | `error: contract not found: notanid` | `$CONTRACT_ID` is empty, mistyped or not a deployed ID. | Use the `C…` ID printed by `deploy`; check it on stellar.expert. |
| 3 | `error: contract not found: CAAAA…AAAA` | Well-formed ID, but nothing is deployed there (wrong network, or testnet was reset). | Use the right `--network`; redeploy if testnet was reset. |
| 4 | `error: reading file /nonexistent.wasm: No such file or directory (os error 2)` | The wasm has not been built, or the path is wrong. | `cargo build --target wasm32v1-none --release`, then use `target/wasm32v1-none/release/bridle_contract.wasm`. |
| 5 | `error: Failed to find config identity for nosuchkey` | The identity name does not exist. | `stellar keys ls`; create it with `stellar keys generate NAME --network testnet --fund`. |
| 6 | `error: Missing required argument 'agent' of type address …` | A function argument was left out. | Add `--agent <value>`; see the argument list in the README. |
| 7 | `error: unexpected argument '--bogus' found` | The function does not take that argument. | Check names with `$I --source owner -- <function> --help`. |
| 8 | `error: unrecognized subcommand 'nosuchfn'` | Function name is misspelled or not in this contract version. | Run `$I --source owner -- --help`; check `supported_interface`. |
| 9 | `error: Account alias "notanaddress" not Found` | An address argument is neither a `G…`/`C…` address nor a known identity. | Pass `$(stellar keys address NAME)` or an identity name. |
| 10 | `error: Missing signing key for account GD4I…6OX4` | The call needs that account's signature (owner or agent) and its key is not in your keys. | Use `--source` with the identity that holds that key. |
| 11 | `HostError: Error(Contract, #1)` | `AlreadyInitialized`: `initialize` was already called. | Deploy a new contract, or skip `initialize`. |
| 12 | `HostError: Error(Contract, #3)` | `NonPositiveAmount`: a cap or amount was `0` or negative. | Pass a positive number in stroops. |
| 13 | `HostError: Error(Contract, #9)` | `NoPendingOwner`: `accept_ownership` with no transfer proposed. | Run `transfer_ownership` first. |

Contract error numbers are defined in [src/errors.rs](../src/errors.rs).
