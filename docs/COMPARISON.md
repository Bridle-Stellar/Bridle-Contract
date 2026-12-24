# Comparison with related Stellar agent-payment projects

Every cell has a source link or says **unverified**. Cells describe only
what the cited public page states, not how a project behaves in practice.
"Unverified" means we could not find a public page stating it. Checked
2026-12-17; projects change, so check the sources.

| | Bridle | OpenZeppelin `stellar-accounts` policies | REAPP | Policywright |
|---|---|---|---|---|
| **Enforcement location** | On-chain Soroban contract that authorizes; a relayer performs the transfer ([README](../README.md#non-goals)). Not yet enforced inside the wallet ([README](../README.md#how-bridle-differs)). | On-chain, as policies of OpenZeppelin's smart-account framework ([repo](https://github.com/OpenZeppelin/stellar-contracts); unverified beyond this, see [src/lib.rs](../src/lib.rs) module docs). | On-chain, per its SCF submission: "every payment authorized, enforced, and recorded on-chain" ([SCF project](https://communityfund.stellar.org/project/reapp-real-agentic-payments-protocol-yeu)). | Unverified (no public page found). |
| **Limits supported** | Per-call max, UTC calendar-day cap, merchant allowlist, kill switch ([README](../README.md#how-bridle-differs)). | Spending limit as a rolling ledger-window total; a separate `recipient_guard` for recipient allowlists ([src/lib.rs](../src/lib.rs) module docs; upstream page unverified). | Mandates that restrict spending by amount, recipient and time ([SCF project](https://communityfund.stellar.org/project/reapp-real-agentic-payments-protocol-yeu); verify there). | Unverified. |
| **Maturity** | v0.2.0, testnet only ([DEPLOYMENTS.md](DEPLOYMENTS.md)); see [AUDIT_READINESS.md](AUDIT_READINESS.md). | Unverified. | Its SCF submission claims operation on mainnet with real USDC; this is the project's own claim, unverified ([SCF project](https://communityfund.stellar.org/project/reapp-real-agentic-payments-protocol-yeu)). | Unverified. |

The Bridle column is Bridle's own documentation. Before merging, a
reviewer should open each source link and confirm the quoted claim.
