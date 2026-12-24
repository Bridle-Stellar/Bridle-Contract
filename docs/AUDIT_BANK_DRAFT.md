# SCF Audit Bank application draft

**Status: draft only; not an application or a claim of eligibility.** This
draft uses repository evidence and the current [Official Rules](
https://stellar.gitbook.io/scf-handbook/supporting-programs/audit-bank/official-rules)
and [Audit Readiness Checklist](
https://stellar.gitbook.io/scf-handbook/supporting-programs/audit-bank/audit-readiness-checklist),
checked on 2026-12-23. Items marked **OPEN** need maintainer confirmation or
additional evidence before submission.

The official intake asks for the project's description and purpose, smart
contract and technical architecture, development status and GitHub
repositories, and previous security practices or audits
([Official Rules, Phase 1](https://stellar.gitbook.io/scf-handbook/supporting-programs/audit-bank/official-rules)).

## Application answers

### 1. Project description and purpose

Bridle is a Stellar Soroban smart-contract project for owner-configured
spending guardrails for an autonomous agent's Stellar wallet. The contract
stores policy and decides whether a spend request meets the configured
limits; it does not hold or transfer tokens. The subsequent payment is a
separate transaction, so the policy only prevents transfers whose path
checks the contract first ([project overview](../README.md),
[threat model](THREAT_MODEL.md)).

**OPEN — applicant/project description:** Confirm the applying legal entity
and its relationship to the Bridle project; the project's repository overview
identifies the three repositories but not an applicant legal entity
([README architecture](../README.md#how-it-fits-together)). The application
must also satisfy the program's SCF-funding and other eligibility rules
([Official Rules, Participant Eligibility](
https://stellar.gitbook.io/scf-handbook/supporting-programs/audit-bank/official-rules#participant-eligibility)).

### 2. Smart-contract and technical architecture

The in-scope component proposed for consideration is the Bridle Contract
repository: a Rust Soroban contract, version 0.2.0, using `soroban-sdk`
27.0.6. Its entry points cover spend decisions, policy and ownership changes,
read-only policy/status queries, and TTL extension
([contract manifest](../Cargo.toml), [audit scope and entry points](
AUDIT_READINESS.md#scope)).

The contract stores an owner's daily cap, per-call maximum, allowlist, agent
set, and kill-switch state. Agent-authorized spend requests are checked
against policy, and decisions are recorded as events. The relayer submits
the separate token transfer after an approval; this transfer is not enforced
by the contract ([threat model: actors and assets](THREAT_MODEL.md#2-actors-and-assets),
[what is enforced vs recorded](THREAT_MODEL.md#4-what-is-enforced-vs-what-is-recorded),
[dataflow diagram](THREAT_MODEL.md#3-dataflow-and-trust-boundaries)).

The contract has been deployed and exercised on Stellar testnet as v0.2.0;
deployment details and transaction evidence are recorded in
[DEPLOYMENTS.md](DEPLOYMENTS.md#v020--testnet--2026-12-04-current). The project
documents itself as testnet-only and unaudited
([README](../README.md), [mainnet readiness checklist](MAINNET_CHECKLIST.md)).

**OPEN — final audit scope:** Decide whether the requested scope is this
contract as currently designed or a future smart-account policy. The
OpenZeppelin smart-account integration is documented as a design, not an
implementation ([design status](OZ_POLICY_DESIGN.md)).

### 3. Development status and GitHub repositories

- **Contract:** [Bridle-Contract](https://github.com/Bridle-Stellar/Bridle-Contract)
  is version 0.2.0 and has a documented Stellar testnet deployment
  ([manifest](../Cargo.toml), [deployment record](DEPLOYMENTS.md)).
- **Backend:** [Bridle-Backend](https://github.com/Bridle-Stellar/Bridle-Backend)
  is the separate relayer repository identified by the project overview
  ([README architecture](../README.md#how-it-fits-together)).
- **Frontend:** [Bridle-Frontend](https://github.com/Bridle-Stellar/Bridle-Frontend)
  is the separate owner-dashboard repository identified by the project
  overview ([README architecture](../README.md#how-it-fits-together)).
- **Contract tests:** The repository documents 42 tests, including seeded
  property tests. It also documents that integration tests against a real
  token contract have not been added, and that the testnet exercise was
  performed manually ([test and build evidence](AUDIT_READINESS.md#build-and-test),
  [known limitations](AUDIT_READINESS.md#known-limitations)).
- **Repository structure:** The README maps the contract's source modules
  and project documentation; whether this meets the program's repo-hygiene
  criterion is for the readiness reviewer to assess
  ([project layout](../README.md#project-layout),
  [Audit Readiness Checklist](https://stellar.gitbook.io/scf-handbook/supporting-programs/audit-bank/audit-readiness-checklist)).

**OPEN — readiness/timing:** Confirm that the code portions submitted for
review are complete, nearly Mainnet-ready, and that an audit is needed
within the program's stated 4–6 week window. The project currently documents
itself as testnet-only and lists outstanding Mainnet readiness items
([Official Rules, Participant Eligibility](
https://stellar.gitbook.io/scf-handbook/supporting-programs/audit-bank/official-rules#participant-eligibility),
[mainnet readiness checklist](MAINNET_CHECKLIST.md)).

### 4. Previous security practices or audits

The repository includes a STRIDE threat model with a dataflow diagram,
trust boundaries, assets, threat scenarios, assumptions, and limitations
([THREAT_MODEL.md](THREAT_MODEL.md)). Unit and property tests cover documented
contract invariants ([invariants and tests](AUDIT_READINESS.md#invariants)).
The GitHub Actions workflow runs formatting, Clippy, tests, a Wasm build,
dependency advisory checks, and a reproducible-build check
([CI workflow](../.github/workflows/ci.yml)).

**No third-party audit has been performed**, per the project's audit-readiness
and Mainnet-readiness records ([AUDIT_READINESS.md](AUDIT_READINESS.md),
[MAINNET_CHECKLIST.md](MAINNET_CHECKLIST.md#1-independent-security-audit--not-done)).
The recorded `cargo audit` workflow audits Rust dependencies; it is not a
Soroban contract scanner, and no self-service scanner report is recorded
([CI workflow](../.github/workflows/ci.yml),
[Mainnet readiness: audit](MAINNET_CHECKLIST.md#1-independent-security-audit--not-done)).

**OPEN — self-service scan and remediation:** The Official Rules list the
results of one self-service tooling option, including identified
vulnerabilities and a remediation plan for critical, high, and medium
findings, among the eligibility criteria. The checklist labels tooling scans
and remediation plans “Optional / Bonus.” Confirm the current interpretation
with the program and, conservatively, provide the scan report and remediation
plan before applying ([Official Rules, Participant Eligibility](
https://stellar.gitbook.io/scf-handbook/supporting-programs/audit-bank/official-rules#participant-eligibility),
[Audit Readiness Checklist](https://stellar.gitbook.io/scf-handbook/supporting-programs/audit-bank/audit-readiness-checklist),
[Stellar security tools](https://developers.stellar.org/docs/tools/developer-tools/security-tools)).

## Eligibility and readiness items to resolve

- **OPEN — SCF funding and other SDF grants:** The application requires SCF
  funding; companies with other commercial SDF grants are ineligible. The
  repository's readiness record says SCF funding is not established, and the
  applicant company's grant status still needs confirmation
  ([audit-readiness checklist](AUDIT_READINESS.md#scf-audit-bank-checklist),
  [Official Rules, Participant Eligibility](
  https://stellar.gitbook.io/scf-handbook/supporting-programs/audit-bank/official-rules#participant-eligibility)).
- **OPEN — KYC and sanctions checks:** Confirm the applicant can pass these
  required checks ([Official Rules, Participant Eligibility](
  https://stellar.gitbook.io/scf-handbook/supporting-programs/audit-bank/official-rules#participant-eligibility)).
- **OPEN — category or traction:** Establish whether the project qualifies
  under a priority category or can provide the applicable non-priority
  traction evidence and review-panel approval. The repository records no
  Mainnet usage and does not establish the required category or traction
  ([audit-readiness checklist](AUDIT_READINESS.md#scf-audit-bank-checklist),
  [Official Rules, Eligible Categories](
  https://stellar.gitbook.io/scf-handbook/supporting-programs/audit-bank/official-rules#eligible-categories)).
- **OPEN — integration tests:** Add and execute integration tests; the
  repository currently says tests use the native test host and that no
  integration tests against a real token contract exist
  ([Audit Readiness Checklist](https://stellar.gitbook.io/scf-handbook/supporting-programs/audit-bank/audit-readiness-checklist),
  [known limitations](AUDIT_READINESS.md#known-limitations)).
- **OPEN — co-payment and audit participation:** Confirm the applicant can
  meet the applicable co-payment and remain responsive throughout the audit.
  For an initial audit the rules describe a 5% upfront co-payment and
  conditions for refund; ability or willingness to pay is not established
  here ([Official Rules, co-payment system](
  https://stellar.gitbook.io/scf-handbook/supporting-programs/audit-bank/official-rules#audit-co-payment-system),
  [Participant Eligibility](https://stellar.gitbook.io/scf-handbook/supporting-programs/audit-bank/official-rules#participant-eligibility)).

## Before submitting

Recheck the [Official Rules](
https://stellar.gitbook.io/scf-handbook/supporting-programs/audit-bank/official-rules)
and [Audit Readiness Checklist](
https://stellar.gitbook.io/scf-handbook/supporting-programs/audit-bank/audit-readiness-checklist),
resolve each **OPEN** item with current evidence, and confirm the application
process with the [program contact](https://stellar.org/grants-and-funding/soroban-audit-bank).
