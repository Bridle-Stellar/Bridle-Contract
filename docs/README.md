# Documentation index

Every document in `docs/`, with what it covers and who it is for:

- **Owner**: sets the spending policy and holds the owner key.
- **Integrator**: builds the relayer, a backend, an indexer or a dashboard on top of the contract.
- **Auditor**: reviews the contract's security and correctness.
- **Contributor**: changes the code or the docs in this repository.

Start with the [root README](../README.md) for what Bridle is and how to build it.

| Document | What it covers | For |
|---|---|---|
| [INTERFACE.md](INTERFACE.md) | Exact on-chain interface: functions, ScVal encoding of return types, `RejectReason` values and error codes. | Integrator, auditor |
| [EVENTS.md](EVENTS.md) | Every event's topics and data, how to fetch events over Soroban RPC, and a decoded testnet example. | Integrator |
| [THREAT_MODEL.md](THREAT_MODEL.md) | Actors, trust boundaries, threat scenarios, and what the contract enforces versus only records. | Auditor, owner, integrator |
| [AUDIT_READINESS.md](AUDIT_READINESS.md) | Audit scope, invariants, known limitations and the Audit Bank readiness checklist. No audit has been done yet. | Auditor |
| [MAINNET_CHECKLIST.md](MAINNET_CHECKLIST.md) | Open items (audit, keys, monitoring, TTL keeper, runbook, caps) that block a mainnet deployment. | Owner, auditor, contributor |
| [KEY_MANAGEMENT.md](KEY_MANAGEMENT.md) | The owner and agent keys: what each can do, where they should live, and how to rotate them. | Owner, integrator |
| [DAY_ROLLOVER.md](DAY_ROLLOVER.md) | How the daily cap resets at midnight UTC, the 2x spend window around midnight, and how to choose caps. | Owner, integrator |
| [COSTS.md](COSTS.md) | Measured resource costs per call, what the numbers mean, and why the allowlist and agent lists are capped. | Owner, integrator, contributor |
| [DEPLOYMENTS.md](DEPLOYMENTS.md) | Every testnet deployment, with contract IDs and transaction hashes you can check on an explorer. | Integrator, auditor |
| [BUILD_VERIFICATION.md](BUILD_VERIFICATION.md) | How to rebuild the wasm and check its hash against a deployed contract. | Auditor, integrator |
| [OZ_POLICY_DESIGN.md](OZ_POLICY_DESIGN.md) | Design notes (not implemented) for running Bridle as an OpenZeppelin smart-account policy, and the gaps found. | Contributor, auditor |
| [translations/ha/QUICKSTART.md](translations/ha/QUICKSTART.md) | Hausa translation of the quick start (build, deploy to testnet, example CLI calls). English is authoritative. | Owner, integrator |
