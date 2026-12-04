# Verifying a wasm build

To check that a deployed contract runs the code in this repository, rebuild
the wasm and compare its SHA-256 with the on-chain wasm hash (shown by
`stellar contract info` or on stellar.expert, and recorded in
[DEPLOYMENTS.md](DEPLOYMENTS.md)).

## What is and isn't reproducible

The `reproducible` CI job builds the wasm twice from scratch, in two
separate target directories, and fails if the bytes differ. The same check
passed locally (Windows, Rust 1.99.0) on 2026-12-04.

The hash is **not** portable across machines, though, because the binary
embeds two pieces of build-environment text in panic-location strings:

- the rustc commit hash (`/rustc/b940084d…/library/core/...`), so the
  compiler version must match exactly;
- the absolute path of the cargo registry source for `soroban-sdk`, e.g.
  `C:\Users\<name>\.cargo\registry\src\index.crates.io-…\soroban-sdk-27.0.6\src\ledger.rs`,
  so the OS (path separators) and `CARGO_HOME` location must also match.

Found by searching the release wasm for `.rs` strings; see the commit that
added this file.

## How releases deal with it

Release wasm files are built by the `release` GitHub Actions workflow on
`ubuntu-latest` with a pinned Rust version, and the release notes give
that version and the SHA-256. To verify a release, rebuild on the same
setup (an `ubuntu-latest` runner, or a Linux machine with the same Rust
version and `CARGO_HOME=/home/runner/.cargo`) using:

```bash
cargo build --locked --target wasm32v1-none --release
sha256sum target/wasm32v1-none/release/bridle_contract.wasm
```

A wasm built on a different OS or with a different `CARGO_HOME` will have a
different hash even from identical source. Making the hash fully portable
(e.g. with `--remap-path-prefix` and a pinned toolchain container) is an
open follow-up.
