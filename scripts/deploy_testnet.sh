#!/usr/bin/env bash
#
# deploy-testnet.sh — deploy bridle_contract.wasm to Stellar testnet, and
# to no other network.
#
# Manual deploy commands are easy to run against the wrong network, so
# this script enforces two rules before anything is signed or submitted:
#
#   1. It refuses to run unless the target network really is testnet.
#      The network's configured passphrase must equal the testnet
#      passphrase ("Test SDF Network ; September 2015"). mainnet,
#      futurenet, a local standalone network, or a network merely *named*
#      "testnet" that points somewhere else are all refused. The check
#      fails closed: if the passphrase cannot be resolved, it refuses too.
#
#   2. It prints exactly two results — the wasm's SHA-256 hash and the
#      deployed contract ID — and never a secret key. Accounts are passed
#      to stellar-cli by `stellar keys` alias (or public address); a raw
#      secret seed given as --source is refused, because a secret on a
#      command line shows up in process listings and shell logs.
#
# Usage:
#   scripts/deploy-testnet.sh [--network NAME] [--source ALIAS] [--wasm PATH]

set -euo pipefail

TESTNET_PASSPHRASE="Test SDF Network ; September 2015"
NETWORK="testnet"
SOURCE="bridle-owner"
WASM="target/wasm32v1-none/release/bridle_contract.wasm"

usage() {
  cat <<EOF
Usage: ${0##*/} [options]

Deploy the Bridle contract wasm to Stellar testnet. Any network whose
passphrase is not the testnet passphrase is refused.

Options:
  --network NAME  network to verify and deploy on (default: ${NETWORK})
  --source NAME   stellar keys alias (or public address) that signs the
                  deploy (default: ${SOURCE}); a secret seed is refused
  --wasm PATH     wasm file to deploy (default: ${WASM})
  -h, --help      show this help and exit

Prints the wasm SHA-256 hash and, on success, the contract ID. Never
prints secret keys.

Exit status: 0 on success, 1 if a safety check or the deploy fails.
EOF
}

die() {
  printf 'error: %s\n' "$*" >&2
  exit 1
}

# Print the configured passphrase of network $1, or nothing if it cannot
# be resolved. Uses the same listing the CLI shows for `network ls -l`.
passphrase_of() {
  stellar network ls -l | awk -v want="$1" '
    /^Name: / { name = substr($0, 7); keep = (name == want) }
    keep && /^Network passphrase: / && !found {
      sub(/^Network passphrase: /, "")
      print
      found = 1
    }
  '
}

# SHA-256 of a file; Soroban's on-chain wasm hash is exactly this value.
sha256_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{ print $1 }'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | awk '{ print $1 }'
  elif command -v openssl >/dev/null 2>&1; then
    openssl dgst -sha256 "$1" | awk '{ print $NF }'
  else
    die "no SHA-256 tool found (tried sha256sum, shasum, openssl)"
  fi
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --network)
      [[ $# -ge 2 ]] || die "--network requires a value"
      NETWORK="$2"
      shift 2
      ;;
    --source)
      [[ $# -ge 2 ]] || die "--source requires a value"
      SOURCE="$2"
      shift 2
      ;;
    --wasm)
      [[ $# -ge 2 ]] || die "--wasm requires a value"
      WASM="$2"
      shift 2
      ;;
    -h | --help)
      usage
      exit 0
      ;;
    *)
      usage >&2
      die "unknown argument: $1"
      ;;
  esac
done

command -v stellar >/dev/null 2>&1 ||
  die "stellar-cli not found on PATH (v22+ required)"

# Refuse anything that is not testnet, before touching the wasm or keys.
passphrase=$(passphrase_of "$NETWORK") ||
  die "could not list configured networks ('stellar network ls -l' failed); refusing to run"
if [[ -z "$passphrase" ]]; then
  die "network '$NETWORK' is not configured or its passphrase could not be resolved; refusing to run — this script only deploys to testnet"
fi
if [[ "$passphrase" != "$TESTNET_PASSPHRASE" ]]; then
  die "network '$NETWORK' is not testnet: its passphrase is '$passphrase', testnet's is '$TESTNET_PASSPHRASE'; refusing to run"
fi

# A secret seed is 56 characters starting with 'S'. Never let one reach a
# command line: it would be visible in the process list and in logs.
if [[ ${#SOURCE} -eq 56 && "$SOURCE" == S* ]]; then
  die "--source is a raw secret seed; refusing. Pass a 'stellar keys' alias or a public address instead"
fi

[[ -f "$WASM" ]] ||
  die "wasm not found at '$WASM'; build it first with 'stellar contract build' (or 'cargo build --target wasm32v1-none --release')"

wasm_hash=$(sha256_file "$WASM")

printf 'Network:        %s (%s)\n' "$NETWORK" "$TESTNET_PASSPHRASE"
printf 'Wasm:           %s\n' "$WASM"
printf 'Wasm SHA-256:   %s\n' "$wasm_hash"
printf 'Signer:         %s\n' "$SOURCE"
printf 'Deploying to %s...\n' "$NETWORK"

deploy_output=$(stellar contract deploy \
  --wasm "$WASM" \
  --source "$SOURCE" \
  --network "$NETWORK")

# The CLI prints the deployed contract's C... address on stdout. Pick out
# the contract ID rather than assuming it is the only line, so extra
# logging cannot silently become the "ID".
contract_id=""
while IFS= read -r line; do
  line=${line//$'\r'/}
  if [[ "$line" =~ C[A-Z2-7]{55} ]]; then
    contract_id="${BASH_REMATCH[0]}"
    break
  fi
done <<<"$deploy_output"
if [[ -z "$contract_id" ]]; then
  die "deploy finished but no contract ID was printed; output was: ${deploy_output:-<empty>}"
fi

printf 'Contract ID:    %s\n' "$contract_id"
