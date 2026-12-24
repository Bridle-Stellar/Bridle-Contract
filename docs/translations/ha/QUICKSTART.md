# Bridle Contract — Fara Cikin Sauri (Hausa)

> **Sigar Turanci:** [README.md](../../../README.md) (Build & test, Deploy to Testnet, Example CLI invocations).
>
> **Bayani game da fassara:** Wannan fassarar Hausa ce ta jagorar fara aiki da ke cikin README na Turanci. Ana jiran mai magana da Hausa a matsayin harshen uwa ya tabbatar da ita. **Sigar Turanci ita ce mai iko.** Idan akwai bambanci tsakanin wannan shafin da na Turanci, a bi na Turanci.
>
> Kalmomin fasaha (kamar *contract*, *wasm*, *testnet*, *owner*, *agent*, *allowlist*, *kill switch*) an bar su da Turanci inda babu sanannen kalmar Hausa.

> **Matsayi: testnet kawai, ba a yi audit ba.** Kada ka yi amfani da shi don kare kuɗi na gaske. Karanta [threat model](../../THREAT_MODEL.md) da [mainnet checklist](../../MAINNET_CHECKLIST.md) kafin wani amfani a mainnet.

## Menene Bridle?

Bridle yana bai wa mutum (wato "owner") damar sanya iyakokin kashe kuɗi ga walat ɗin Stellar na wani AI agent mai aiki da kansa. Wannan Soroban contract shi ne tushen gaskiya na waɗannan iyakoki. Wani relayer daban (ba ya cikin wannan repo) yana kiran `check_and_record_spend` kafin ya tura duk wani biyan kuɗi na agent, kuma dole ne ya ɗauki ƙin amincewa a matsayin tsayawa gaba ɗaya.

Owner yana saita iyakar kashewa ta kowace rana (daily cap), iyakar kowane kira (per-call max), da jerin 'yan kasuwa da aka yarda a biya (allowlist). Contract ɗin yana yanke hukunci kan kowace buƙatar kashewa bisa waɗannan dokoki, kuma yana rubuta sakamakon a kan blockchain.

Contract ɗin ba ya riƙe kuɗi kuma ba ya tura su. Yana hana biyan kuɗi ne kawai idan hanyar biyan ta fara tambayar sa.

## 1. Gina da gwaji (Build & test)

Ana buƙatar Rust 1.84 ko sama da haka, tare da target ɗin `wasm32v1-none`:

```bash
rustup target add wasm32v1-none
```

Gudanar da unit tests:

```bash
cargo test
```

Gina wasm ɗin da za a tura (deploy):

```bash
# Soroban CLI (stellar-cli) v22+ — yana zaɓar target ɗin da ya dace da kansa:
stellar contract build
# ko kuma da cargo kai tsaye:
cargo build --target wasm32v1-none --release
```

Fayil ɗin da aka gina yana a `target/wasm32v1-none/release/bridle_contract.wasm`.

## 2. Tura zuwa Testnet (Deploy)

Akwai tura-tura da aka riga aka yi a testnet, tare da kowace umarni da transaction hash, a cikin [DEPLOYMENTS.md](../../DEPLOYMENTS.md). Don tura naka:

```bash
# Sau ɗaya kawai: saita testnet network da identities.
stellar network add testnet \
  --rpc-url https://soroban-testnet.stellar.org \
  --network-passphrase "Test SDF Network ; September 2015"
stellar keys generate owner --network testnet --fund
stellar keys generate agent --network testnet --fund

# Tura contract ɗin.
stellar contract deploy \
  --wasm target/wasm32v1-none/release/bridle_contract.wasm \
  --source owner \
  --network testnet
# -> yana buga adireshin contract ɗin (C...); yi amfani da shi a matsayin CONTRACT_ID a ƙasa.
```

## 3. Misalan umarnin CLI

Maye gurbin `CONTRACT_ID` da kuma contract id na token ɗin (misali USDC na testnet) da ainihin ƙima. `--source` yana zaɓar wanda key ɗinsa zai sa hannu kan transaction ɗin. Kiran `require_auth()` a cikin contract yana buƙatar adireshin da aka ambata a parameter shi ma ya sa hannu.

```bash
# Farawa (initialize): daily cap na 1_000_0000000 stroops, 300_0000000 a kowane kira (decimals 7, tsarin SEP-41).
stellar contract invoke --id $CONTRACT_ID --source owner --network testnet -- \
  initialize --owner owner --agent agent --token $TOKEN_ID \
  --daily_cap 10000000000 --per_call_max 3000000000

# Amincewa da ɗan kasuwa (merchant).
stellar contract invoke --id $CONTRACT_ID --source owner --network testnet -- \
  add_allowlist_entry --destination $MERCHANT_ID --category compute

# Agent yana neman kashe kuɗi (dole ne `agent` ya sa hannu kan transaction ɗin).
stellar contract invoke --id $CONTRACT_ID --source agent --network testnet -- \
  check_and_record_spend --agent agent --destination $MERCHANT_ID \
  --token $TOKEN_ID --amount 500000000

# Karanta policy da matsayin kashewa na yanzu (ba a buƙatar mai sa hannu).
stellar contract invoke --id $CONTRACT_ID --source owner --network testnet -- get_policy
stellar contract invoke --id $CONTRACT_ID --source owner --network testnet -- get_spend_status

# Tsayar da komai cikin gaggawa (kill switch) / ci gaba.
stellar contract invoke --id $CONTRACT_ID --source owner --network testnet -- \
  set_kill_switch --active true
stellar contract invoke --id $CONTRACT_ID --source owner --network testnet -- \
  set_kill_switch --active false

# Sabunta iyakoki.
stellar contract invoke --id $CONTRACT_ID --source owner --network testnet -- \
  update_daily_cap --new_cap 20000000000
stellar contract invoke --id $CONTRACT_ID --source owner --network testnet -- \
  update_per_call_max --new_max 5000000000

# Mika mallaka a matakai biyu (ownership transfer).
stellar contract invoke --id $CONTRACT_ID --source owner --network testnet -- \
  transfer_ownership --new_owner new_owner
stellar contract invoke --id $CONTRACT_ID --source new_owner --network testnet -- \
  accept_ownership
```

## Abin da za a karanta na gaba

- [docs/README.md](../../README.md) — jerin dukkan takardun aikin (da Turanci).
- [INTERFACE.md](../../INTERFACE.md) — cikakken bayanin ayyukan contract ɗin (da Turanci).
