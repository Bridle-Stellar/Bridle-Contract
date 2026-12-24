# Common tasks for Bridle-Contract. Install `just` from
# https://github.com/casey/just (optional: every recipe is one or two plain
# cargo or stellar commands, copied from CI, and nothing here is needed to
# build the contract). List the recipes with `just`.

wasm_path := "target/wasm32v1-none/release/bridle_contract.wasm"

# Show the available recipes.
default:
    @just --list

# Build the contract natively (also type-checks the tests with `just test`).
build:
    cargo build

# Run the unit tests on the native target.
test:
    cargo test

# Check formatting and run clippy with warnings as errors (as CI does).
lint:
    cargo fmt --all -- --check
    cargo clippy --all-targets -- -D warnings

# Format the code.
fmt:
    cargo fmt --all

# Build the release wasm for Soroban.
wasm:
    cargo build --target wasm32v1-none --release
    @echo "wasm: {{wasm_path}}"

# Build the API docs (rustdoc) and open them.
doc:
    cargo doc --no-deps --lib --open

# Print the worst-case resource costs (see docs/COSTS.md). Needs the release wasm.
cost-report: wasm
    cargo test --release cost_report -- --ignored --nocapture

# Everything CI runs on every pull request: lint, test, wasm build.
ci: lint test wasm
