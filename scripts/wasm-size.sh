#!/usr/bin/env bash
# Compare the release wasm against the size budget in wasm-size-budget.txt.
#
#   scripts/wasm-size.sh check    fail if the wasm grew past budget + tolerance
#   scripts/wasm-size.sh update   write the current size into the budget file
#
# Build the wasm first:
#   cargo build --target wasm32v1-none --release
# See docs/WASM_SIZE.md.
set -euo pipefail

WASM="${WASM:-target/wasm32v1-none/release/bridle_contract.wasm}"
BUDGET_FILE="${BUDGET_FILE:-wasm-size-budget.txt}"
mode="${1:-check}"

if [ ! -f "$WASM" ]; then
  echo "::error::wasm not found at $WASM. Build it first: cargo build --target wasm32v1-none --release"
  exit 1
fi
size=$(wc -c < "$WASM" | tr -d '[:space:]')

# Read "key=value" from the budget file, ignoring comments.
get() {
  { grep -E "^$1=" "$BUDGET_FILE" 2>/dev/null || true; } | head -n 1 | cut -d= -f2 | tr -d '[:space:]'
}
budget=$(get bytes)
tolerance=$(get tolerance_percent)
tolerance=${tolerance:-2}

summary() {
  if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
    echo "$1" >> "$GITHUB_STEP_SUMMARY"
  fi
}

case "$mode" in
  update)
    cat > "$BUDGET_FILE" <<EOF
# Size budget for the release wasm (target/wasm32v1-none/release/bridle_contract.wasm).
# Checked by scripts/wasm-size.sh in CI. See docs/WASM_SIZE.md.
# Update with: cargo build --target wasm32v1-none --release && scripts/wasm-size.sh update
bytes=$size
tolerance_percent=$tolerance
EOF
    echo "Wrote budget: $size bytes (tolerance ${tolerance}%) to $BUDGET_FILE"
    ;;
  check)
    if [ -z "$budget" ] || [ "$budget" = "0" ]; then
      echo "::notice::No wasm size budget is set yet. Current size: $size bytes. Run scripts/wasm-size.sh update and commit $BUDGET_FILE."
      summary "Wasm size: **$size bytes** (no budget set yet, see docs/WASM_SIZE.md)"
      exit 0
    fi
    limit=$(( budget + budget * tolerance / 100 ))
    delta=$(( size - budget ))
    if [ "$size" -gt "$limit" ]; then
      echo "::error::Wasm size budget exceeded. Budget: $budget bytes (+${tolerance}% tolerance = $limit). New size: $size bytes ($delta bytes over budget). If the growth is intended, run scripts/wasm-size.sh update and commit $BUDGET_FILE; see docs/WASM_SIZE.md."
      summary "Wasm size: **$size bytes**, budget $budget bytes (limit $limit). **Over budget by $(( size - limit )) bytes.**"
      exit 1
    fi
    echo "Wasm size OK: $size bytes (budget $budget, limit $limit)"
    summary "Wasm size: **$size bytes** (budget $budget, limit $limit, change $delta bytes)"
    ;;
  *)
    echo "usage: $0 [check|update]" >&2
    exit 2
    ;;
esac
