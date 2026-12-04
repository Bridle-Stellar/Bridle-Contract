# Deployments

Every deployment of this contract that anyone has exercised on-chain is
recorded here, with the real transaction hashes so each step can be checked
on a block explorer.

## v0.2.0 — Testnet — 2026-12-04 (current)

| | |
|---|---|
| Network | Stellar testnet (`Test SDF Network ; September 2015`) |
| RPC | `https://soroban-testnet.stellar.org` |
| Contract ID | [`CB37KG4IANPFXWKGP47LX5Y64P7PK6YY7IO4I6423E65ETTFRS6APTPU`](https://stellar.expert/explorer/testnet/contract/CB37KG4IANPFXWKGP47LX5Y64P7PK6YY7IO4I6423E65ETTFRS6APTPU) |
| Wasm hash | `289e1cb1930a50f0152734b5aff6702ee8f3669d593d6afb456c1bb4340f8b17` (equal to the SHA-256 of the local build) |
| Built from | branch `release/v0.2.0` at `0dd7106`, Rust 1.99.0, `cargo build --target wasm32v1-none --release`, on Windows. A Linux CI build of the same commit will have a different hash; see [BUILD_VERIFICATION.md](BUILD_VERIFICATION.md). |
| Tooling | stellar-cli 28.1.0 |
| Deployed | 2026-12-04 14:38 UTC (ledger 6074294) |
| `version()` / `supported_interface()` | `"0.2.0"` / `2` |

**This is a new contract ID.** v0.2.0 can't upgrade v0.1.0 in place (the
storage layout of a pending ownership transfer changed and v0.1.0 has no
upgrade function). Bridle Backend and Bridle Frontend must be pointed at the
new ID; the v0.1.0 contract below keeps its old state and rules.

Same throwaway accounts, token and policy as v0.1.0 (below): owner
`GD4I…6OX4`, agent `GCPV…LL5M`, merchant `GD57…OMDP`, native XLM SAC,
daily cap 1,000 XLM, per-call max 300 XLM.

### What was run, and what happened

Every transaction below has status `SUCCESS` from RPC `getTransaction`.

| # | Step | Result | Ledger | Transaction |
|---|---|---|---|---|
| 1 | Upload wasm | ok | 6074293 | [`3b166aa9…8174`](https://stellar.expert/explorer/testnet/tx/3b166aa917e2cc52e8b16d4854f124a58524e91fafe658ac0e1c7746e47d8174) |
| 2 | Create contract | ok | 6074294 | [`3adb6c94…a2a7`](https://stellar.expert/explorer/testnet/tx/3adb6c94f615f95d8573eae7e335934819945883fd5923e763d3079eeb72a2a7) |
| 3 | `initialize` | ok | 6074297 | [`d3c05a15…c264`](https://stellar.expert/explorer/testnet/tx/d3c05a15e77f7d462f2c111924299d0240a4069d82c48e1d2a8b14037200c264) |
| 4 | `add_allowlist_entry` (merchant, `compute`) | `allowlist_entry_added` | 6074299 | [`4e20b251…3cc7`](https://stellar.expert/explorer/testnet/tx/4e20b2515bfcdf35ca359f7f6cf733a18ed8bd94990d7dd8821be0a44e483cc7) |
| — | `version`, `supported_interface` (simulated) | `"0.2.0"`, `2` | — | read-only, not submitted |
| — | `preview_spend` 50 XLM (simulated) | `Approved`, spent 50 / remaining 950 | — | read-only, not submitted |
| 5 | `check_and_record_spend` 50 XLM | `Approved`, spent 50 / remaining 950 (same as the preview) | 6074301 | [`5a221f19…3162`](https://stellar.expert/explorer/testnet/tx/5a221f19930af2d5c8947c283a2a2c61dae744a0dce1e68e01308851ee8d3162) |
| 6 | `check_and_record_spend` 400 XLM | `Rejected(ExceedsPerCallMax)` | 6074302 | [`0370030f…0a1e`](https://stellar.expert/explorer/testnet/tx/0370030f1de701b9785246030f88d1698a36e25adac764eda7a26958295a0a1e) |
| 7 | `set_kill_switch true` | `kill_switch_toggled` | 6074303 | [`dc06d1cc…9f51`](https://stellar.expert/explorer/testnet/tx/dc06d1cc51b73c90c2a5472c4019ee61966becd1934095724d2ec6652d619f51) |
| 8 | `check_and_record_spend` 50 XLM (kill switch on) | `Rejected(KillSwitchActive)` | 6074304 | [`8fcaddc8…eaa6`](https://stellar.expert/explorer/testnet/tx/8fcaddc85376ed0bfa29b88fa8887ab10ae6c597c311037ab8eebfd42cbfeaa6) |
| 9 | `set_kill_switch false` | `kill_switch_toggled` | 6074306 | [`5be053da…9ddb`](https://stellar.expert/explorer/testnet/tx/5be053daf2430179c9c67d988c6d211c5813a481ae71984252f2b451432f9ddb) |
| 10 | `transfer_ownership` (to the merchant account) | `ownership_transfer_proposed`, `expires_at_ledger` 6195268 | 6074308 | [`f743d155…38aa`](https://stellar.expert/explorer/testnet/tx/f743d1557687dcd1202ee568abdba5563e519ba609df75fffafad943629d38aa) |
| 11 | `cancel_ownership_transfer` | `ownership_transfer_cancelled` | 6074309 | [`f2ca626c…2111`](https://stellar.expert/explorer/testnet/tx/f2ca626cca8a902abbe31c4282d90c55c97843212be666175afc822f7e3b2111) |
| 12 | `extend_ttl` (sent with `--send=yes`) | ok | 6074312 | [`4d679988…b498`](https://stellar.expert/explorer/testnet/tx/4d679988d479f525e0dc462064b8279290256d3afd5d1e4e006d442ad2efb498) |

Final reads: `get_spend_status` returned `spent_today = 500000000`, so only
step 5 moved the counter. `get_policy` shows the original owner (the
transfer in step 10 was cancelled in step 11).

The CLI first ran `extend_ttl` as a simulation only and didn't submit it,
because the TTL was already at its maximum right after deployment, so the
simulated footprint had no writes. Step 12 forces submission with
`--send=yes`. A keeper should do the same, or just call it once the TTL has
actually dropped.

Full transaction hashes:

```text
upload wasm                3b166aa917e2cc52e8b16d4854f124a58524e91fafe658ac0e1c7746e47d8174
create contract            3adb6c94f615f95d8573eae7e335934819945883fd5923e763d3079eeb72a2a7
initialize                 d3c05a15e77f7d462f2c111924299d0240a4069d82c48e1d2a8b14037200c264
add_allowlist_entry        4e20b2515bfcdf35ca359f7f6cf733a18ed8bd94990d7dd8821be0a44e483cc7
spend approved             5a221f19930af2d5c8947c283a2a2c61dae744a0dce1e68e01308851ee8d3162
spend over per-call        0370030f1de701b9785246030f88d1698a36e25adac764eda7a26958295a0a1e
kill switch on             dc06d1cc51b73c90c2a5472c4019ee61966becd1934095724d2ec6652d619f51
spend while killed         8fcaddc85376ed0bfa29b88fa8887ab10ae6c597c311037ab8eebfd42cbfeaa6
kill switch off            5be053daf2430179c9c67d988c6d211c5813a481ae71984252f2b451432f9ddb
transfer_ownership         f743d1557687dcd1202ee568abdba5563e519ba609df75fffafad943629d38aa
cancel_ownership_transfer  f2ca626cca8a902abbe31c4282d90c55c97843212be666175afc822f7e3b2111
extend_ttl                 4d679988d479f525e0dc462064b8279290256d3afd5d1e4e006d442ad2efb498
```

### Commands

```bash
cargo build --target wasm32v1-none --release
stellar contract upload --wasm target/wasm32v1-none/release/bridle_contract.wasm \
  --source bridle-owner --network testnet
stellar contract deploy --wasm-hash 289e1cb1930a50f0152734b5aff6702ee8f3669d593d6afb456c1bb4340f8b17 \
  --source bridle-owner --network testnet --alias bridle-v2
CONTRACT_ID=CB37KG4IANPFXWKGP47LX5Y64P7PK6YY7IO4I6423E65ETTFRS6APTPU
TOKEN_ID=$(stellar contract id asset --asset native --network testnet)
MERCHANT_ID=$(stellar keys address bridle-merchant)
I="stellar contract invoke --id $CONTRACT_ID --network testnet"

$I --source bridle-owner -- initialize --owner bridle-owner --agent bridle-agent \
  --token $TOKEN_ID --daily_cap 10000000000 --per_call_max 3000000000
$I --source bridle-owner -- add_allowlist_entry --destination $MERCHANT_ID --category compute
$I --source bridle-owner -- version                 # "0.2.0"
$I --source bridle-owner -- supported_interface     # 2
$I --source bridle-owner -- preview_spend --agent bridle-agent --destination $MERCHANT_ID \
  --token $TOKEN_ID --amount 500000000              # {"Approved":{...}}
$I --source bridle-agent -- check_and_record_spend --agent bridle-agent \
  --destination $MERCHANT_ID --token $TOKEN_ID --amount 500000000
$I --source bridle-agent -- check_and_record_spend --agent bridle-agent \
  --destination $MERCHANT_ID --token $TOKEN_ID --amount 4000000000
$I --source bridle-owner -- set_kill_switch --active true
$I --source bridle-agent -- check_and_record_spend --agent bridle-agent \
  --destination $MERCHANT_ID --token $TOKEN_ID --amount 500000000
$I --source bridle-owner -- set_kill_switch --active false
$I --source bridle-owner -- transfer_ownership --new_owner bridle-merchant
$I --source bridle-owner -- cancel_ownership_transfer
$I --source bridle-owner --send=yes -- extend_ttl
$I --source bridle-owner -- get_spend_status
# {"daily_cap":"10000000000","period_start":1796342400,"remaining_today":"9500000000","spent_today":"500000000"}
```

## v0.1.0 (superseded) — Testnet — 2026-10-08

Superseded by v0.2.0 above. Kept as a historical record. This deployment
never extends its TTL, so it may be archived.

| | |
|---|---|
| Network | Stellar testnet (`Test SDF Network ; September 2015`) |
| RPC | `https://soroban-testnet.stellar.org` (protocol 29) |
| Contract ID | [`CAICNEKY4YT7M2K56RTI47WBFAUE2KZRKHZIYPFPQWGB23DDERZJVUK5`](https://stellar.expert/explorer/testnet/contract/CAICNEKY4YT7M2K56RTI47WBFAUE2KZRKHZIYPFPQWGB23DDERZJVUK5) |
| Wasm hash | `90650cce54be8dd8e969d414b04eb2b08cccf08708f7cc1e25fbdd6c116c7ee1` |
| Built from | `main` at `5df6a36` with Rust 1.99.0, `cargo build --target wasm32v1-none --release` |
| Tooling | stellar-cli 28.1.0 |
| Deployed | 2026-10-08 15:02 UTC (ledger 5089631) |

> Testnet is reset periodically by SDF. If the contract ID above no longer
> resolves, testnet has been wiped since this deployment; the transaction
> hashes below stay valid as a historical record on explorers that keep
> archived data. Re-run the steps below to get a fresh deployment and add
> a new section above this one.

### Accounts used

All three are throwaway testnet identities funded by Friendbot. Their secret
keys exist only in the deployer's local `stellar keys` store and are not in
this repository.

| Role | Address |
|---|---|
| Owner | `GD4IDHGFDQAOSFCXLXAK5FDNI5GHKLDZJEEC6Z7O5J5IMP3G5ATJ6OX4` |
| Agent | `GCPV6J54IAAW7YKYF23KOEVGIHXEU5UH4LRCB3KTPECGXLPCDWGXLL5M` |
| Merchant (allowlisted destination) | `GD57XJTA237YNXWO6N3PAJKLZPIDKV77OJK7OCCFHVOZAOC6WQJ5OMDP` |
| Governed token (native XLM SAC) | `CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC` |

Policy: daily cap `10000000000` (1,000 XLM), per-call max `3000000000`
(300 XLM). Amounts are in stroops (7 decimals).

### What was run, and what happened

| # | Step | Result | Ledger | Transaction |
|---|---|---|---|---|
| 1 | Upload wasm | ok | 5089629 | [`1d3be34b…3351`](https://stellar.expert/explorer/testnet/tx/1d3be34b8bdefe9f1bcfb0f1fd8edc8ba74714d9550811aefe585a8b71be3351) |
| 2 | Create contract | ok | 5089631 | [`f0f09b8b…e96a`](https://stellar.expert/explorer/testnet/tx/f0f09b8b7f834dcc6101c9face257be2d27dc349d3a614b361c5fd09e279e96a) |
| 3 | `initialize` | ok | 5089634 | [`c1fae4dd…3edb`](https://stellar.expert/explorer/testnet/tx/c1fae4ddb3de305de596d0682c39b813c636669ab7d58bf16f073d9fef1c3edb) |
| 4 | `add_allowlist_entry` (merchant, `compute`) | `allowlist_entry_added` | 5089635 | [`5ff0b8c3…eb45`](https://stellar.expert/explorer/testnet/tx/5ff0b8c3c9e547c489b0b5fdf3c79078e9bfc289bef623c39f17d84b7ed4eb45) |
| 5 | `check_and_record_spend` 50 XLM | `Approved`, spent 50 / remaining 950 | 5089637 | [`d1b87880…f04d`](https://stellar.expert/explorer/testnet/tx/d1b87880c1f4998c82ce9616442d874261a1ea769bca33603adb43893e2df04d) |
| 6 | `check_and_record_spend` 400 XLM | `Rejected(ExceedsPerCallMax)` | 5089639 | [`80a7da49…8cc0`](https://stellar.expert/explorer/testnet/tx/80a7da492f7099c91238f5335f1ef7d323d39614e77d7c664d67a4e41e548cc0) |
| 7 | `set_kill_switch true` | `kill_switch_toggled` | 5089641 | [`81ce1572…4f56`](https://stellar.expert/explorer/testnet/tx/81ce1572df7312f97e96baa8f44540dcfa8727506c990423a09524c2af8c4f56) |
| 8 | `check_and_record_spend` 50 XLM (kill switch on) | `Rejected(KillSwitchActive)` | 5089643 | [`028cbb60…7e10`](https://stellar.expert/explorer/testnet/tx/028cbb609e5d5828558684ffba3974ea98b184f8311955556994a214f99b7e10) |
| 9 | `set_kill_switch false` | `kill_switch_toggled` | 5089644 | [`0f0e9513…08da`](https://stellar.expert/explorer/testnet/tx/0f0e9513297508d52e9a86d1b14375d75602c7d7260b6d6187bbae24c41008da) |

Steps 6 and 8 are rejections, and both transactions still **succeeded**.
That is by design: a policy rejection returns `SpendOutcome::Rejected` and
emits `spend_rejected` rather than reverting (see the README's "Why a
rejected spend doesn't revert the transaction"). Only the spend in step 5
moved the daily counter; the final `get_spend_status` read shows
`spent_today = 500000000`, i.e. the two rejected requests recorded nothing.

Full transaction hashes:

```text
upload wasm            1d3be34b8bdefe9f1bcfb0f1fd8edc8ba74714d9550811aefe585a8b71be3351
create contract        f0f09b8b7f834dcc6101c9face257be2d27dc349d3a614b361c5fd09e279e96a
initialize             c1fae4ddb3de305de596d0682c39b813c636669ab7d58bf16f073d9fef1c3edb
add_allowlist_entry    5ff0b8c3c9e547c489b0b5fdf3c79078e9bfc289bef623c39f17d84b7ed4eb45
spend approved         d1b87880c1f4998c82ce9616442d874261a1ea769bca33603adb43893e2df04d
spend over per-call    80a7da492f7099c91238f5335f1ef7d323d39614e77d7c664d67a4e41e548cc0
kill switch on         81ce1572df7312f97e96baa8f44540dcfa8727506c990423a09524c2af8c4f56
spend while killed     028cbb609e5d5828558684ffba3974ea98b184f8311955556994a214f99b7e10
kill switch off        0f0e9513297508d52e9a86d1b14375d75602c7d7260b6d6187bbae24c41008da
```

### Commands

These are the commands as run, in order. `bridle-owner`, `bridle-agent` and
`bridle-merchant` are local `stellar keys` aliases.

```bash
rustup target add wasm32v1-none
cargo build --target wasm32v1-none --release

stellar keys generate bridle-owner    --network testnet --fund
stellar keys generate bridle-agent    --network testnet --fund
stellar keys generate bridle-merchant --network testnet --fund

TOKEN_ID=$(stellar contract id asset --asset native --network testnet)
MERCHANT_ID=$(stellar keys address bridle-merchant)

stellar contract deploy \
  --wasm target/wasm32v1-none/release/bridle_contract.wasm \
  --source bridle-owner --network testnet --alias bridle
CONTRACT_ID=CAICNEKY4YT7M2K56RTI47WBFAUE2KZRKHZIYPFPQWGB23DDERZJVUK5

stellar contract invoke --id $CONTRACT_ID --source bridle-owner --network testnet -- \
  initialize --owner bridle-owner --agent bridle-agent --token $TOKEN_ID \
  --daily_cap 10000000000 --per_call_max 3000000000

stellar contract invoke --id $CONTRACT_ID --source bridle-owner --network testnet -- \
  add_allowlist_entry --destination $MERCHANT_ID --category compute

stellar contract invoke --id $CONTRACT_ID --source bridle-agent --network testnet -- \
  check_and_record_spend --agent bridle-agent --destination $MERCHANT_ID \
  --token $TOKEN_ID --amount 500000000
# {"Approved":{"remaining_today":"9500000000","spent_today":"500000000"}}

stellar contract invoke --id $CONTRACT_ID --source bridle-agent --network testnet -- \
  check_and_record_spend --agent bridle-agent --destination $MERCHANT_ID \
  --token $TOKEN_ID --amount 4000000000
# {"Rejected":"ExceedsPerCallMax"}

stellar contract invoke --id $CONTRACT_ID --source bridle-owner --network testnet -- \
  set_kill_switch --active true

stellar contract invoke --id $CONTRACT_ID --source bridle-agent --network testnet -- \
  check_and_record_spend --agent bridle-agent --destination $MERCHANT_ID \
  --token $TOKEN_ID --amount 500000000
# {"Rejected":"KillSwitchActive"}

stellar contract invoke --id $CONTRACT_ID --source bridle-owner --network testnet -- \
  set_kill_switch --active false

stellar contract invoke --id $CONTRACT_ID --source bridle-owner --network testnet -- get_spend_status
# {"daily_cap":"10000000000","period_start":1791417600,"remaining_today":"9500000000","spent_today":"500000000"}
```

To see the emitted events:

```bash
stellar events --network testnet --id $CONTRACT_ID --start-ledger 5089629 --output json
```

## Mainnet

Not deployed. There is no mainnet deployment and none is planned until the
contract has had an independent security review.
