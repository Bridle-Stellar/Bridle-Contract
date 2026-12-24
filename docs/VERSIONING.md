# Versioning and compatibility

Bridle has two numbers.

| | Crate version | Interface revision |
|---|---|---|
| Where | `Cargo.toml`; `version()` returns it, e.g. `"0.2.0"` | `supported_interface()` returns an integer, currently `2` |
| Meaning | The release, following [SemVer](https://semver.org/) | The on-chain contract surface clients depend on |
| Bumps when | Every release | A function signature, event shape or error code changes, or stored data changes incompatibly |
| Patch release | Bumps | Does **not** bump if the interface is unchanged |

Revision `1` was v0.1.0, which had no `supported_interface` function: a
missing function means revision 1. While the crate is 0.x, a minor bump may
change the interface. There is no upgrade function, so a new interface
revision is a new contract ID ([ADR-0004](adr/0004-no-upgrade-function.md)).

## Client-side check

Check the revision before building or signing transactions, and treat any
failure as "incompatible":

```bash
EXPECTED=2
REV=$(stellar contract invoke --id $CONTRACT_ID --network testnet \
  --source owner -- supported_interface 2>/dev/null || echo 1)
[ "$REV" = "$EXPECTED" ] || { echo "Unsupported Bridle interface: $REV"; exit 1; }
```

Use `version()` for display and bug reports, not for compatibility checks.
