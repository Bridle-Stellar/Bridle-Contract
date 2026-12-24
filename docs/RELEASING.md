# Releasing

Ordered checklist, matching [.github/workflows/release.yml](../.github/workflows/release.yml)
and the format of [DEPLOYMENTS.md](DEPLOYMENTS.md). Replace `X.Y.Z`.

1. **Bump the version** in `Cargo.toml` to `X.Y.Z`. If the on-chain
   interface changed, also bump `INTERFACE_VERSION` in `src/lib.rs`
   ([VERSIONING.md](VERSIONING.md)). Commit the updated `Cargo.lock`; the
   workflow builds with `--locked`.
2. **Update CHANGELOG.md**: rename `[Unreleased]` content into a
   `## [X.Y.Z] - YYYY-MM-DD` heading. The workflow copies the section
   starting at that exact heading into the release notes.
3. **Check locally**:
   ```bash
   cargo fmt --all -- --check
   cargo clippy --all-targets -- -D warnings
   cargo test --locked
   ```
4. **Merge to `main`** through a pull request.
5. **Tag and push** from the merged commit. The tag must equal
   `v` + the `Cargo.toml` version, or the workflow fails its tag check:
   ```bash
   git checkout main && git pull
   git tag vX.Y.Z && git push origin vX.Y.Z
   ```
6. **Wait for the Release workflow.** It runs the tests, builds the wasm on
   `ubuntu-latest` with the pinned Rust version, and publishes a GitHub
   Release with `bridle_contract.wasm`, `bridle_contract.wasm.sha256` and
   the CHANGELOG section.
7. **Record the wasm hash** from the release notes. To check it yourself,
   follow [BUILD_VERIFICATION.md](BUILD_VERIFICATION.md).
8. **Deploy to testnet** with the released wasm (a new contract ID, see
   [ADR-0004](adr/0004-no-upgrade-function.md)):
   ```bash
   gh release download vX.Y.Z --pattern bridle_contract.wasm
   stellar contract upload --wasm bridle_contract.wasm --source owner --network testnet
   stellar contract deploy --wasm-hash <WASM_HASH> --source owner --network testnet
   ```
   Then run `initialize`, add an allowlist entry, and check `version()` and
   `supported_interface()` ([COOKBOOK steps](../README.md#example-cli-invocations)).
9. **Update DEPLOYMENTS.md**: add a `vX.Y.Z` section with contract ID, wasm
   hash, build details, ledger, every transaction hash and the commands
   run; mark the previous section superseded.
10. **Notify downstream**: open an issue or PR in
    [Bridle Backend](https://github.com/Bridle-Stellar/Bridle-Backend) and
    [Bridle Frontend](https://github.com/Bridle-Stellar/Bridle-Frontend)
    with the new contract ID and interface revision.
