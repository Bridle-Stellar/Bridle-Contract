# Wasm size budget

A larger wasm costs more to upload and deploy, so CI flags unexpected
growth. The `wasm size` job in `.github/workflows/ci.yml` runs
`scripts/wasm-size.sh check` against the release wasm built by the
`check` job.

## How the check works

`wasm-size-budget.txt` holds two numbers:

| Key | Meaning |
|---|---|
| `bytes` | The accepted size of `bridle_contract.wasm`, in bytes. `0` means "not set yet": the job prints the current size and passes. |
| `tolerance_percent` | How far above `bytes` the build may go before the job fails. Default 2. |

The job fails when `size > bytes + bytes * tolerance_percent / 100`, with a
message that names the old budget, the limit and the new size:

```text
Wasm size budget exceeded. Budget: 31000 bytes (+2% tolerance = 31620).
New size: 32400 bytes (1400 bytes over budget). ...
```

## Setting or updating the budget

The budget has to come from a real build, so it is not guessed in a PR:

```bash
cargo build --target wasm32v1-none --release
scripts/wasm-size.sh update      # rewrites wasm-size-budget.txt
git add wasm-size-budget.txt
```

Do this

- once, to switch the gate on (the file ships with `bytes=0`), and
- in the same PR as any change that grows the wasm on purpose. Say why in
  the PR description (for example "adds the guardian role, +1.2 KB").

Because `release` builds are only reproducible on the same OS and Rust
version (see [BUILD_VERIFICATION.md](BUILD_VERIFICATION.md)), record the
budget from a CI build or from the same Rust version CI uses, not from a
different toolchain. The tolerance exists to absorb small differences
between compiler releases; a bigger jump should be investigated, not
absorbed.

Check locally with `scripts/wasm-size.sh check` after building.
