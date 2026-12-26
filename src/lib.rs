//! Bridle Contract - Rule validation with explicit RejectReason ordering
//!
//! On-chain policy-enforcement layer for Bridle. Bridle lets a human
//! ("the owner") set spending guardrails for an autonomous AI agent's
//! Stellar wallet; this contract is the source of truth for those
//! guardrails. A separate off-chain relayer (not part of this repo) calls
//! [`BridleContract::check_and_record_spend`] before forwarding any agent
//! payment, and must not forward a payment this contract declined.
//!
//! Think of it as a programmable allowance: the owner sets a daily cap, a
//! per-call maximum, and a merchant allowlist; the contract decides every
//! spend request against them and records the result, with no codehttps://github.com/Bridle-Stellar/Bridle-Contract/pulls path
//! that lets the agent or a relayer change the rules or get an approval
//! past them.
//!
//! This contract holds no funds. The payment is a separate SEP-41
//! transfer that the relayer submits after an `Approved` result, so the
//! decision only stops payments whose path asks this contract first. See
//! `docs/THREAT_MODEL.md`, "What is enforced vs what is recorded".
//!
//! ## Auth model (read this before integrating)
//!
//! There are two identities involved in a spend: the **relayer**, an
//! off-chain service that submits the Stellar transaction and pays its
//! fee, and the **agent**, the AI system whose spending is being guarded.
//! The question this contract has to answer is: whose authorization is
//! sufficient to approve a spend?
//!
//! **Decision: the agent's own key authorizes every spend, via Soroban's
//! native authorization framework — not the relayer's identity.**
//! `check_and_record_spend` calls `agent.require_auth()`. Soroban's auth
//! framework binds a signed authorization entry to the *exact* invocation
//! it was signed for — this contract, this function, these exact
//! arguments (destination, token, amount) — so a valid authorization here
//! is cryptographic proof that the agent itself requested precisely this
//! spend. The relayer submits the transaction and supplies that
//! authorization entry, but it cannot fabricate one, alter its arguments,
//! or reuse it for a different spend. **This means a compromised relayer
//! cannot approve a spend the agent never signed off on** — the whole
//! point of putting this guardrail on-chain instead of purely in the
//! relayer's backend.
//!
//! What the relayer's identity *is* trusted for: submitting the
//! transaction, and by implication which agent+destination+token+amount
//! it chooses to construct and ask the agent to sign in the first place.
//! It cannot get an approval past the owner's caps, allowlist, or kill
//! switch, because those are checked here regardless of who submits the
//! call. It *can* submit an agent-signed transfer without asking this
//! contract, and a stolen agent key can sign transfers directly; neither
//! touches this contract, so neither is prevented by it (threat model
//! scenarios S1 and S2).
//!
//! We did not need to simplify this to a "v1 trusts the relayer" model —
//! requiring `agent.require_auth()` is the standard, idiomatic way to
//! authorize a Soroban contract call and costs nothing extra to implement
//! correctly, so there is no weaker fallback documented here.
//!
//! ## Why declined spends don't revert
//!
//! `check_and_record_spend` never panics or returns a contract error for
//! a policy decision (kill switch, allowlist, caps) — seeing "your spend
//! was rejected because X" is a normal, expected outcome that the
//! relayer and dashboard need recorded as history, not an exceptional
//! failure. If a policy rejection instead reverted the transaction,
//! Soroban would roll back the whole call — on most RPC configurations
//! that also discards the very events this function exists to produce,
//! leaving no on-chain trace of the attempt. So a declined request still
//! completes successfully and emits a `spend_rejected` event describing
//! why; the relayer reads the returned [`policy::SpendOutcome`] and must
//! not forward payment when it's `Rejected`.
//!
//! The one thing that *does* still hard-fail the transaction is
//! `agent.require_auth()` itself: an invocation lacking a valid signed
//! authorization from the named agent traps immediately. That's not a
//! policy decision to log, it's a missing signature — the same as any
//! other unauthorized Soroban call.
//!
//! ## Relationship to OpenZeppelin's `stellar-accounts`
//!
//! OpenZeppelin's Stellar contracts (`stellar-accounts`) ship a spending
//! limit *policy* module, and we evaluated it before writing this
//! contract, per the project's own guidance to build on solid primitives
//! rather than reimplement them. We chose not to depend on it:
//!
//! - It's a plug-in for OpenZeppelin's own smart-account /
//!   context-rule / verifier framework (multisig, WebAuthn, etc.) —
//!   adopting it means adopting that whole account architecture, not
//!   just a spend-limit check, for a contract that just needs a single
//!   owner and a small agent set.
//! - Its limit is a rolling ledger-window total, not a calendar-day cap,
//!   and it has no per-call max or kill switch. (OpenZeppelin has since
//!   added a separate `recipient_guard` policy for recipient allowlists.)
//!
//! What we *did* take from it: the pattern of tracking a running spend
//! total against a window and lazily rolling it over on read, rather than
//! needing a scheduled/cron-style reset. See [`policy::effective_spend_state`].
//! A future version could go the other direction and expose Bridle's
//! checks as a policy plugin *for* an OpenZeppelin smart account, if
//! multisig ownership becomes a goal — the storage layout here was kept
//! deliberately simple so that migration stays possible.

#![no_std]
// The API docs are built with `--document-private-items`, so links from
// public items (including the specs `#[contractimpl]` generates) to the
// private modules resolve and render.
#![allow(rustdoc::private_intra_doc_links)]

mod errors;
mod events;
mod policy;
mod storage;

use soroban_sdk::{
    contract, contractimpl, panic_with_error, Address, BytesN, Env, String, Symbol, Vec,
};

/// Interface revision reported by `supported_interface`. See its docs.
pub const INTERFACE_VERSION: u32 = 3;

use errors::Error;
use policy::{
    day_start, effective_spend_state, remaining_budget, PolicySnapshot, RejectReason, SpendOutcome,
    day_start, effective_spend_state, AgentSpendStatus, PolicySnapshot, RejectReason, SpendOutcome,
    SpendReceipt, SpendStatus,
};
use storage::{AllowlistEntry, ChangeKind, PendingChange, PendingOwnership, Policy, SpendState};

#[contract]
pub struct BridleContract;

#[contractimpl]
impl BridleContract {
    /// One-time setup. Registers `owner`, one initial `agent`, and the
    /// starting policy (governed `token`, `daily_cap`, `per_call_max`).
    /// The kill switch starts off and the allowlist starts empty — the
    /// owner must explicitly approve destinations before the agent can
    /// spend anywhere.
    ///
    /// Requires `owner`'s authorization, so the address that ends up
    /// controlling policy is always the one that actually asked to
    /// initialize the contract, not whichever address happened to submit
    /// the transaction.
    ///
    /// # Panics
    /// - If the contract has already been initialized ([`Error::AlreadyInitialized`]).
    /// - If `daily_cap` or `per_call_max` is not positive ([`Error::NonPositiveAmount`]).
    pub fn initialize(
        env: Env,
        owner: Address,
        agent: Address,
        token: Address,
        daily_cap: i128,
        per_call_max: i128,
    ) {
        if env.storage().instance().has(&storage::DataKey::Owner) {
            panic_with_error!(&env, Error::AlreadyInitialized);
        }
        owner.require_auth();
        storage::bump(&env);
        require_positive(&env, daily_cap);
        require_positive(&env, per_call_max);

        storage::set_owner(&env, &owner);
        let mut agents = Vec::new(&env);
        agents.push_back(agent);
        storage::set_agents(&env, &agents);
        storage::set_policy(
            &env,
            &Policy {
                token,
                daily_cap,
                per_call_max,
                kill_switch: false,
            },
        );
        storage::set_allowlist(&env, &Vec::new(&env));
        storage::set_spend_state(
            &env,
            &SpendState {
                period_start: day_start(env.ledger().timestamp()),
                spent_today: 0,
            },
        );
    }

    // 2. InsufficientFunds
    if request.balance < request.required_funds {
        return Err(RejectReason::InsufficientFunds);
    }

    /// Evaluate a spend request from `agent` to `destination` for `amount`
    /// of `token`, and record it if approved. This is the only function
    /// in the contract that can advance the daily spend counter — there
    /// is deliberately no other way to touch it, so the counter can never
    /// drift from what was actually approved here.
    ///
    /// Requires `agent.require_auth()`: the transaction must carry a
    /// signed authorization from `agent` for this exact call (same
    /// contract, same function, same `destination`/`token`/`amount`) —
    /// see the module-level "Auth model" docs. This traps immediately if
    /// missing; it is not a policy outcome and is not reflected in the
    /// returned [`SpendOutcome`].
    ///
    /// Checks are evaluated in this order, and the first one that fails
    /// determines the rejection reason reported in the event and return
    /// value:
    /// 1. `amount` is positive ([`RejectReason::InvalidAmount`]).
    /// 2. `agent` is in the registered agent set ([`RejectReason::UnknownAgent`]).
    /// 3. The kill switch is off ([`RejectReason::KillSwitchActive`]).
    /// 4. `token` matches the policy's governed token ([`RejectReason::WrongToken`]).
    /// 5. `destination` is on the allowlist ([`RejectReason::DestinationNotAllowed`]).
    /// 6. `amount` does not exceed the per-call max ([`RejectReason::ExceedsPerCallMax`]).
    /// 7. If `agent` has a per-agent daily cap set, `amount` does not push
    ///    that agent's cumulative spend today over its cap
    ///    ([`RejectReason::ExceedsAgentDailyCap`]).
    /// 8. `amount` does not push today's cumulative spend over the global
    ///    daily cap ([`RejectReason::ExceedsDailyCap`]).
    ///
    /// A rejection at any step still completes the transaction
    /// successfully and emits a `spend_rejected` event — see the
    /// module-level docs on why. **The relayer must treat
    /// `SpendOutcome::Rejected` as a hard "do not forward this payment"
    /// signal**; this contract has no custody of funds and cannot stop
    /// the relayer from moving them anyway, it can only refuse to
    /// authorize.
    pub fn check_and_record_spend(
        env: Env,
        agent: Address,
        destination: Address,
        token: Address,
        amount: i128,
    ) -> SpendOutcome {
        storage::require_initialized(&env);
        agent.require_auth();
        // Bump on every spend attempt, approved or not: a rejected spend
        // is still activity, and it keeps the guardrails reachable.
        storage::bump(&env);

        apply_spend(&env, &agent, &destination, &token, amount)
    }

    /// Same as [`Self::check_and_record_spend`], plus a 32-byte `reference`
    /// (for x402, a hash of the paid resource). On approval it emits the usual
    /// `spend_approved` event unchanged, followed by a `spend_referenced`
    /// event whose topics are the agent and the reference, so a receipt can
    /// be matched to the resource it paid for. Old clients that only decode
    /// `spend_approved` keep working.
    ///
    /// The reference is a fixed `BytesN<32>`, so its size limit is enforced by
    /// the type. It is an argument of the call, so the agent's signed
    /// authorization covers it: a relayer cannot swap it. It is public on
    /// chain: use a hash, never a URL or an identifier that reveals what was
    /// bought. A rejected spend emits no `spend_referenced` event.
    pub fn check_and_record_spend_with_ref(
        env: Env,
        agent: Address,
        destination: Address,
        token: Address,
        amount: i128,
        reference: BytesN<32>,
    ) -> SpendOutcome {
        storage::require_initialized(&env);
        agent.require_auth();
        storage::bump(&env);

        let outcome = apply_spend(&env, &agent, &destination, &token, amount);
        if let SpendOutcome::Approved(_) = outcome {
            events::spend_referenced(&env, &agent, &reference, &destination, &token, amount);
        }
        outcome
    }

    /// Dry run of [`BridleContract::check_and_record_spend`]: returns the exact
    /// [`SpendOutcome`] that call would return right now for the same
    /// arguments, but writes nothing, emits no event, extends no TTL and
    /// requires no authorization. Both functions run the same internal
    /// rule function, so they cannot disagree.
    ///
    /// Use it to show "would this be approved?" in a dashboard or SDK
    /// before asking the agent to sign. It is advisory only: the real
    /// decision is the one `check_and_record_spend` makes when the signed
    /// transaction lands, and policy or today's spend can change in
    /// between. It also does not check that `agent` can produce a valid
    /// signature; only the real call does that.
    ///
    /// # Panics
    /// - If the contract has not been initialized ([`Error::NotInitialized`]).
    pub fn preview_spend(
        env: Env,
        agent: Address,
        destination: Address,
        token: Address,
        amount: i128,
    ) -> SpendOutcome {
        storage::require_initialized(&env);
        evaluate_spend(&env, &agent, &destination, &token, amount).outcome
    }

    // ---------------------------------------------------------------
    // Public reads — no auth required; a dashboard needs to display
    // these without holding any key.
    // ---------------------------------------------------------------

    /// Full policy snapshot: owner, registered agents, governed token,
    /// caps, kill-switch state, and the allowlist. One read for a
    /// dashboard to render the current guardrails.
    pub fn get_policy(env: Env) -> PolicySnapshot {
        storage::require_initialized(&env);
        let policy = storage::get_policy(&env);
        PolicySnapshot {
            owner: storage::get_owner(&env),
            agents: storage::get_agents(&env),
            token: policy.token,
            daily_cap: policy.daily_cap,
            per_call_max: policy.per_call_max,
            kill_switch: policy.kill_switch,
            allowlist: storage::get_allowlist(&env),
            loosen_delay_ledgers: storage::get_loosen_delay(&env),
            pending_changes: storage::get_pending_changes(&env),
            guardian: storage::get_guardian(&env),
        }
    }

    /// Whether `address` is currently a registered agent. A cheaper check
    /// than [`Self::get_policy`] for clients that only need membership:
    /// it reads the agent set and nothing else. Read-only: it writes no
    /// storage, extends no TTL and emits no event. An agent removed with
    /// [`Self::remove_agent`] reports `false` from the next ledger on.
    ///
    /// # Panics
    /// - If the contract is not initialized ([`Error::NotInitialized`]).
    pub fn is_agent(env: Env, address: Address) -> bool {
        storage::require_initialized(&env);
        storage::get_agents(&env).contains(&address)
    }

    /// Current calendar day's cumulative spend and remaining budget.
    /// Computed on the fly against the ledger's current timestamp — if
    /// the stored counter belongs to a previous day, this reports a
    /// fresh day (spent = 0) without needing anyone to have called
    /// `check_and_record_spend` yet today to "trigger" the reset.
    ///
    /// `remaining_today` is never negative: if the owner lowers the
    /// daily cap below what was already spent today, it is reported as
    /// `0` until the next UTC day starts. Spends in the meantime are
    /// rejected with [`RejectReason::ExceedsDailyCap`].
    pub fn get_spend_status(env: Env) -> SpendStatus {
        storage::require_initialized(&env);
        let policy = storage::get_policy(&env);
        let now = env.ledger().timestamp();
        let state = effective_spend_state(now, &storage::get_spend_state(&env));
        SpendStatus {
            period_start: state.period_start,
            spent_today: state.spent_today,
            remaining_today: remaining_budget(policy.daily_cap, state.spent_today),
            daily_cap: policy.daily_cap,
        }
    }

    /// Amount left in today's daily cap, never negative. Uses the effective
    /// (rolled-over) state like [`Self::get_spend_status`]: on a new day it
    /// is the whole cap. If the owner lowered the cap below what was already
    /// spent today, it is 0 rather than negative.
    ///
    /// # Panics
    /// - If the contract has not been initialized ([`Error::NotInitialized`]).
    pub fn get_remaining_today(env: Env) -> i128 {
        storage::require_initialized(&env);
        let policy = storage::get_policy(&env);
        let state = effective_spend_state(env.ledger().timestamp(), &storage::get_spend_state(&env));
        (policy.daily_cap - state.spent_today).max(0)
    }

    /// The minimum number of ledgers required between one agent's approved
    /// spends. 0 means the rule is off (the default).
    pub fn get_min_spend_gap(env: Env) -> u32 {
        storage::require_initialized(&env);
        storage::get_min_gap(&env)
    }

    /// The crate version this wasm was built from, e.g. `"0.2.0"`. Taken
    /// from `Cargo.toml` at compile time.
    pub fn version(env: Env) -> String {
        String::from_str(&env, env!("CARGO_PKG_VERSION"))
    }

    /// The on-chain interface revision, as a plain integer. Off-chain code
    /// (Backend, SDK, Frontend) should compare this against the revision
    /// it was written for before building or signing transactions.
    ///
    /// It is bumped only when a function signature, `#[contracttype]`,
    /// event shape or error code changes, so a patch release that keeps
    /// the interface keeps the number. `1` was v0.1.0 (which had no such
    /// function: a missing function means revision 1); `2` is v0.2.0.
    pub fn supported_interface(_env: Env) -> u32 {
        INTERFACE_VERSION
    }

    // ---------------------------------------------------------------
    // Liveness — no auth required.
    // ---------------------------------------------------------------

    /// Extend the contract instance's and code's TTL to the full
    /// [`storage::INSTANCE_EXTEND_TO`] (30 days of ledgers). Requires no
    /// authorization and changes no policy state, so anyone (the owner,
    /// the relayer, or a scheduled keeper job) can call it to keep the
    /// guardrails from being archived during a quiet period. The caller
    /// pays the rent for the extension.
    ///
    /// Every state-changing function already extends the TTL once it has
    /// fallen below [`storage::INSTANCE_BUMP_THRESHOLD`], so a contract in
    /// regular use doesn't need this; it exists for long idle periods.
    ///
    /// # Panics
    /// - If the contract has not been initialized ([`Error::NotInitialized`]).
    pub fn extend_ttl(env: Env) {
        storage::require_initialized(&env);
        storage::bump_full(&env);
    }

    // ---------------------------------------------------------------
    // Owner-only management. Every one of these calls `require_auth()`
    // on the address currently stored as owner — not on a parameter the
    // caller supplies — so possessing any other key (including an
    // agent's) can never satisfy it.
    // ---------------------------------------------------------------

    /// Set a new daily spend cap, in the policy's governed token's
    /// smallest unit. Takes effect immediately, including for spends
    /// already recorded today (if today's spend already exceeds the new,
    /// lower cap, further spends today are rejected until the next day
    /// rolls over — this does not retroactively fail anything already
    /// approved). While that is true, [`Self::get_spend_status`] reports
    /// `remaining_today` as `0`, never a negative value.
    ///
    /// # Panics
    /// - If not called with the owner's authorization.
    /// - If `new_cap` is not positive ([`Error::NonPositiveAmount`]).
    pub fn update_daily_cap(env: Env, new_cap: i128) {
        let owner = storage::get_owner(&env);
        owner.require_auth();
        storage::bump(&env);
        require_positive(&env, new_cap);

        let mut policy = storage::get_policy(&env);
        if new_cap > policy.daily_cap && storage::get_loosen_delay(&env) > 0 {
            queue_change(&env, ChangeKind::DailyCap(new_cap));
            return;
        }
        if new_cap < policy.daily_cap {
            drop_pending(&env, |kind| matches!(kind, ChangeKind::DailyCap(_)));
        }
        policy.daily_cap = new_cap;
        storage::set_policy(&env, &policy);
        events::daily_cap_updated(&env, new_cap);
    }

    /// Set or update a per-agent daily spend cap, in the policy's governed
    /// token's smallest unit. Takes effect immediately, including against
    /// spends already recorded by `agent` today. The global `daily_cap`
    /// still applies in addition to this cap.
    ///
    /// # Panics
    /// - If not called with the owner's authorization.
    /// - If `daily_cap` is not positive ([`Error::NonPositiveAmount`]).
    /// - If `agent` is not registered ([`Error::AgentNotFound`]).
    pub fn set_agent_daily_cap(env: Env, agent: Address, daily_cap: i128) {
        let owner = storage::get_owner(&env);
        owner.require_auth();
        storage::bump(&env);
        require_positive(&env, daily_cap);

        if !storage::get_agents(&env).contains(&agent) {
            panic_with_error!(&env, Error::AgentNotFound);
        }
        storage::set_agent_daily_cap(&env, &agent, daily_cap);
        events::agent_daily_cap_updated(&env, &agent, daily_cap);
    }

    /// Remove a per-agent daily spend cap so `agent` is once again governed
    /// only by the global `daily_cap`.
    ///
    /// # Panics
    /// - If not called with the owner's authorization.
    /// - If `agent` is not registered ([`Error::AgentNotFound`]).
    pub fn clear_agent_daily_cap(env: Env, agent: Address) {
        let owner = storage::get_owner(&env);
        owner.require_auth();
        storage::bump(&env);

        if !storage::get_agents(&env).contains(&agent) {
            panic_with_error!(&env, Error::AgentNotFound);
        }
        storage::remove_agent_daily_cap(&env, &agent);
        events::agent_daily_cap_cleared(&env, &agent);
    }

    /// Set a new per-call maximum, in the policy's governed token's
    /// smallest unit.
    ///
    /// # Panics
    /// - If not called with the owner's authorization.
    /// - If `new_max` is not positive ([`Error::NonPositiveAmount`]).
    pub fn update_per_call_max(env: Env, new_max: i128) {
        let owner = storage::get_owner(&env);
        owner.require_auth();
        storage::bump(&env);
        require_positive(&env, new_max);

        let mut policy = storage::get_policy(&env);
        if new_max > policy.per_call_max && storage::get_loosen_delay(&env) > 0 {
            queue_change(&env, ChangeKind::PerCallMax(new_max));
            return;
        }
        if new_max < policy.per_call_max {
            drop_pending(&env, |kind| matches!(kind, ChangeKind::PerCallMax(_)));
        }
        policy.per_call_max = new_max;
        storage::set_policy(&env, &policy);
        events::per_call_max_updated(&env, new_max);
    }

    /// Approve a destination address, tagging it with `category` (e.g.
    /// `"compute"`, `"data"`, `"api"`). The category is **reserved, not
    /// enforced in v0.x** (see [`storage::AllowlistEntry`]). It is recorded
    /// now so category-based rules can be added later without re-tagging
    /// every existing entry.
    ///
    /// # Panics
    /// - If not called with the owner's authorization.
    /// - If `destination` is already on the allowlist ([`Error::DestinationAlreadyAllowed`]).
    pub fn add_allowlist_entry(env: Env, destination: Address, category: Symbol) {
        let owner = storage::get_owner(&env);
        owner.require_auth();
        storage::bump(&env);

        let entry = AllowlistEntry {
            destination,
            category,
        };
        if storage::get_loosen_delay(&env) > 0 {
            // Validate now so a change that could never apply is rejected
            // up front instead of sitting in the queue.
            let mut probe = storage::get_allowlist(&env);
            push_allowlist_entry(&env, &mut probe, &entry.destination, &entry.category);
            queue_change(&env, ChangeKind::AddAllowlistEntry(entry));
            return;
        }
        add_allowlist_now(&env, &entry);
    }

    /// Approve several destinations in one transaction. Each entry is
    /// checked exactly as [`Self::add_allowlist_entry`] would check it,
    /// including against earlier entries in the same batch. The batch is
    /// all-or-nothing: any failing entry reverts the whole call, so the
    /// allowlist is unchanged and no events are emitted. On success one
    /// `allowlist_entry_added` event is emitted per entry, in order.
    ///
    /// # Panics
    /// - If not called with the owner's authorization.
    /// - If any destination is already allowed, or appears twice in
    ///   `entries` ([`Error::DestinationAlreadyAllowed`]).
    /// - If the batch would take the allowlist past
    ///   [`storage::MAX_ALLOWLIST_ENTRIES`] ([`Error::AllowlistFull`]).
    pub fn add_allowlist_entries(env: Env, entries: Vec<AllowlistEntry>) {
        let owner = storage::get_owner(&env);
        owner.require_auth();
        storage::bump(&env);

        if storage::get_loosen_delay(&env) > 0 {
            let mut probe = storage::get_allowlist(&env);
            for entry in entries.iter() {
                push_allowlist_entry(&env, &mut probe, &entry.destination, &entry.category);
                queue_change(&env, ChangeKind::AddAllowlistEntry(entry));
            }
            return;
        }
        let mut allowlist = storage::get_allowlist(&env);
        for entry in entries.iter() {
            push_allowlist_entry(&env, &mut allowlist, &entry.destination, &entry.category);
        }
        storage::set_allowlist(&env, &allowlist);
        for entry in entries.iter() {
            events::allowlist_entry_added(&env, &entry.destination, &entry.category);
        }
    }

    /// Remove a destination from the allowlist. Spends already recorded
    /// against it are untouched; only future spend attempts are affected.
    ///
    /// # Panics
    /// - If not called with the owner's authorization.
    /// - If `destination` is not on the allowlist ([`Error::DestinationNotFound`]).
    pub fn remove_allowlist_entry(env: Env, destination: Address) {
        let owner = storage::get_owner(&env);
        owner.require_auth();
        storage::bump(&env);

        let allowlist = storage::get_allowlist(&env);
        let index = allowlist.iter().position(|e| e.destination == destination);
        match index {
            Some(i) => {
                let mut allowlist = allowlist;
                allowlist.remove(i as u32);
                storage::set_allowlist(&env, &allowlist);
                events::allowlist_entry_removed(&env, &destination);
                drop_pending(&env, |kind| {
                    matches!(kind, ChangeKind::AddAllowlistEntry(e) if e.destination == destination)
                });
            }
            None => panic_with_error!(&env, Error::DestinationNotFound),
        }
    }

    /// Register an additional address allowed to call
    /// `check_and_record_spend`. See the module doc on `DataKey::Agents`
    /// for why this is a small set rather than a single address.
    ///
    /// # Panics
    /// - If not called with the owner's authorization.
    /// - If `agent` is already registered ([`Error::AgentAlreadyRegistered`]).
    pub fn add_agent(env: Env, agent: Address) {
        let owner = storage::get_owner(&env);
        owner.require_auth();
        storage::bump(&env);

        if storage::get_loosen_delay(&env) > 0 {
            let mut probe = storage::get_agents(&env);
            push_agent(&env, &mut probe, &agent);
            queue_change(&env, ChangeKind::AddAgent(agent));
            return;
        }
        add_agent_now(&env, &agent);
    }

    /// Deregister an agent address; it immediately loses the ability to
    /// have spends approved (existing signed-but-unsubmitted
    /// authorizations from it still fail the membership check on
    /// submission, same as any other rejection path).
    ///
    /// # Panics
    /// - If not called with the owner's authorization.
    /// - If `agent` is not registered ([`Error::AgentNotFound`]).
    /// - If `agent` is the only registered agent ([`Error::CannotRemoveLastAgent`]) —
    ///   removing it would leave the contract unable to approve any spend
    ///   at all, which is never what "revoke this one agent" means; flip
    ///   the kill switch instead if the goal is to stop all spending.
    pub fn remove_agent(env: Env, agent: Address) {
        let owner = storage::get_owner(&env);
        owner.require_auth();
        storage::bump(&env);

        let agents = storage::get_agents(&env);
        if agents.len() <= 1 {
            panic_with_error!(&env, Error::CannotRemoveLastAgent);
        }
        let index = agents.iter().position(|a| a == agent);
        match index {
            Some(i) => {
                let mut agents = agents;
                agents.remove(i as u32);
                storage::set_agents(&env, &agents);
                // Drop a stale pause so re-adding the agent later starts active.
                let mut paused = storage::get_paused_agents(&env);
                if let Some(p) = paused.iter().position(|a| a == agent) {
                    paused.remove(p as u32);
                    storage::set_paused_agents(&env, &paused);
                }
                events::agent_removed(&env, &agent);
                drop_pending(&env, |kind| matches!(kind, ChangeKind::AddAgent(a) if *a == agent));
            }
            None => panic_with_error!(&env, Error::AgentNotFound),
        }
    }

    /// Pause (`true`) or resume (`false`) one registered agent. A paused agent's
    /// spends are rejected with [`RejectReason::AgentPaused`]; every other agent
    /// is unaffected, unlike the kill switch. Tightening and loosening are both
    /// immediate. Setting the state an agent already has is a no-op that emits
    /// no event.
    ///
    /// # Panics
    /// - If not called with the owner's authorization.
    /// - If `agent` is not registered ([`Error::AgentNotFound`]).
    pub fn set_agent_paused(env: Env, agent: Address, paused: bool) {
        let owner = storage::get_owner(&env);
        owner.require_auth();
        storage::bump(&env);

        if !storage::get_agents(&env).contains(&agent) {
            panic_with_error!(&env, Error::AgentNotFound);
        }
        let mut list = storage::get_paused_agents(&env);
        let position = list.iter().position(|a| a == agent);
        match (paused, position) {
            (true, None) => list.push_back(agent.clone()),
            (false, Some(i)) => {
                list.remove(i as u32);
            }
            _ => return,
        }
        storage::set_paused_agents(&env, &list);
        events::agent_pause_changed(&env, &agent, paused);
    }

    /// Flip the kill switch. `true` instantly blocks every spend
    /// regardless of caps or allowlist, taking effect on the very next
    /// `check_and_record_spend` call — there is no grace period.
    ///
    /// # Panics
    /// - If not called with the owner's authorization.
    pub fn set_kill_switch(env: Env, active: bool) {
        let owner = storage::get_owner(&env);
        owner.require_auth();
        storage::bump(&env);

        let mut policy = storage::get_policy(&env);
        policy.kill_switch = active;
        storage::set_policy(&env, &policy);
        events::kill_switch_toggled(&env, active);
    }

    /// Step 1 of ownership transfer: propose `new_owner`. Policy control
    /// stays with the current owner — who can still call every owner-only
    /// function, including proposing a different `new_owner` or none at
    /// all by transferring to themselves — until `new_owner` calls
    /// [`BridleContract::accept_ownership`]. Two steps rather than one so a
    /// mistyped or unreachable address can't accidentally lock the
    /// contract's policy controls forever.
    ///
    /// The proposal expires after
    /// [`storage::OWNERSHIP_TRANSFER_EXPIRY_LEDGERS`] ledgers (about 7
    /// days). A pending transfer that nobody claims would otherwise sit
    /// there indefinitely, and if the proposed key later leaked, whoever
    /// held it could take over the contract. Proposing again replaces any
    /// earlier proposal and restarts the clock; the owner can also withdraw
    /// it with [`BridleContract::cancel_ownership_transfer`].
    ///
    /// # Panics
    /// - If not called with the current owner's authorization.
    pub fn transfer_ownership(env: Env, new_owner: Address) {
        let owner = storage::get_owner(&env);
        owner.require_auth();
        storage::bump(&env);

        let expires_at_ledger = env
            .ledger()
            .sequence()
            .saturating_add(storage::OWNERSHIP_TRANSFER_EXPIRY_LEDGERS);
        storage::set_pending_owner(
            &env,
            &PendingOwnership {
                new_owner: new_owner.clone(),
                expires_at_ledger,
            },
        );
        events::ownership_transfer_proposed(&env, &owner, &new_owner, expires_at_ledger);
    }

    // 4. InvalidParameters
    if !request.params_valid {
        return Err(RejectReason::InvalidParameters);
    }

    // 5. Unauthorized
    if !request.authorized {
        return Err(RejectReason::Unauthorized);
    }

    // 6. Expired
    if !request.not_expired {
        return Err(RejectReason::Expired);
    }

    // 7. Conflict
    if request.state_conflict {
        return Err(RejectReason::Conflict);
    }

    // 8. InternalError
    if request.internal_error {
        return Err(RejectReason::InternalError);
    }

    Ok(Response)
}

/// Collects all failing rules without returning early.
/// This is used for testing to verify all failures are detected.
///
/// Returns a Vec<RejectReason> in the order they were checked (which matches
/// the precedence order documented in docs/INTERFACE.md).
pub fn find_all_failures(request: &Request) -> Vec<RejectReason> {
    let mut failures = Vec::new();

    if !request.signature_valid {
        failures.push(RejectReason::InvalidSignature);
    }

    if request.balance < request.required_funds {
        failures.push(RejectReason::InsufficientFunds);
    }

    if request.rate_limit_remaining == 0 {
        failures.push(RejectReason::RateLimitExceeded);
    }

    if !request.params_valid {
        failures.push(RejectReason::InvalidParameters);
    }

    if !request.authorized {
        failures.push(RejectReason::Unauthorized);
    }

    if !request.not_expired {
        failures.push(RejectReason::Expired);
    }

    if request.state_conflict {
        failures.push(RejectReason::Conflict);
    }

    if request.internal_error {
        failures.push(RejectReason::InternalError);
    }

    failures
}

/// Policy represents the rules and limits that govern spending.
///
/// This is used for deterministic parity testing between preview and real spend.
#[derive(Debug, Clone, Default)]
pub struct Policy {
    /// Maximum spend allowed per transaction
    pub max_spend: u64,
    /// Minimum balance that must remain after transaction
    pub min_balance: u64,
    /// Daily spending limit
    pub daily_limit: u64,
    /// Whether this policy requires additional authorization for large spends
    pub requires_approval_for_large_spend: bool,
    /// Approval threshold for large spends
    pub large_spend_threshold: u64,
}

/// Preview a spend to determine the outcome without executing.
///
/// Checks run in this order and the first failure wins:
/// `InvalidAmount`, `UnknownAgent`, `AgentPaused`, `KillSwitchActive`, `WrongToken`,
/// `DestinationNotAllowed`, `ExceedsPerCallMax`, `ExceedsDailyCap`.
fn evaluate_spend(
    env: &Env,
    agent: &Address,
    destination: &Address,
    token: &Address,
    amount: i128,
) -> SpendEvaluation {
    let policy = storage::get_policy(env);
    let now = env.ledger().timestamp();
    let state = effective_spend_state(now, &storage::get_spend_state(env));
    let agent_state = effective_spend_state(now, &storage::get_agent_spend_state(env, agent));
    let agent_cap = storage::get_agent_daily_cap(env, agent);

    // `None` only if the sum overflows i128, which can only happen with
    // absurd owner-set caps; treat it as over the cap rather than trap.
    let spent_after = state.spent_today.checked_add(amount);
    let agent_spent_after = agent_state.spent_today.checked_add(amount);

    // Off when the gap is 0. Compared in ledger sequence numbers.
    let gap = storage::get_min_gap(env);
    let too_soon = gap > 0
        && storage::get_last_spend(env, agent)
            .is_some_and(|last| env.ledger().sequence() < last.saturating_add(gap));

    let reason = if amount <= 0 {
        Some(RejectReason::InvalidAmount)
    } else if !storage::get_agents(env).contains(agent) {
        Some(RejectReason::UnknownAgent)
    } else if storage::get_paused_agents(env).contains(agent) {
        Some(RejectReason::AgentPaused)
    } else if policy.kill_switch {
        Some(RejectReason::KillSwitchActive)
    } else if *token != policy.token {
        Some(RejectReason::WrongToken)
    } else if !is_allowed(env, destination) {
        Some(RejectReason::DestinationNotAllowed)
    } else if amount > policy.per_call_max {
        Some(RejectReason::ExceedsPerCallMax)
    } else if agent_cap.is_some_and(|cap| agent_spent_after.is_none_or(|s| s > cap)) {
        Some(RejectReason::ExceedsAgentDailyCap)
    } else if spent_after.is_none_or(|s| s > policy.daily_cap) {
        Some(RejectReason::ExceedsDailyCap)
    } else if too_soon {
        Some(RejectReason::SpendTooSoon)
    } else {
        None
    };

    let outcome = match (reason, spent_after, agent_spent_after) {
        (None, Some(spent_today), Some(_)) => SpendOutcome::Approved(SpendReceipt {
            spent_today,
            remaining_today: remaining_budget(policy.daily_cap, spent_today),
        }),
        (Some(reason), _, _) => SpendOutcome::Rejected(reason),
        // Unreachable: `spent_after == None` or `agent_spent_after == None`
        // always yields a reason above.
        (None, None, _) => SpendOutcome::Rejected(RejectReason::ExceedsDailyCap),
        (None, _, None) => SpendOutcome::Rejected(RejectReason::ExceedsAgentDailyCap),
    };
    SpendEvaluation {
        outcome,
        period_start: state.period_start,
        agent_spent_today: agent_spent_after.unwrap_or(agent_state.spent_today),
    }

    if request.balance < policy.min_balance {
        return Err(RejectReason::InsufficientFunds);
    }

    if request.required_funds > policy.daily_limit {
        return Err(RejectReason::RateLimitExceeded);
    }

    if policy.requires_approval_for_large_spend
        && request.required_funds > policy.large_spend_threshold
        && !request.authorized
    {
        return Err(RejectReason::Unauthorized);
    }

    Ok(Response)
}

/// Execute the actual spend operation.
///
/// This function performs the real spend and returns the result.
/// For determinism, it should always produce the same result as `preview_spend`
/// for the same policy and request.
pub fn spend(policy: &Policy, request: &Request) -> Result<Response, RejectReason> {
    validate_request(request)?;

    // Additional policy checks (must match preview_spend exactly)
    if request.required_funds > policy.max_spend {
        return Err(RejectReason::InvalidParameters);
    }

    if request.balance < policy.min_balance {
        return Err(RejectReason::InsufficientFunds);
    }

    if request.required_funds > policy.daily_limit {
        return Err(RejectReason::RateLimitExceeded);
    }

    if policy.requires_approval_for_large_spend
        && request.required_funds > policy.large_spend_threshold
        && !request.authorized
    {
        return Err(RejectReason::Unauthorized);
    }

    Ok(Response)
}

/// Run parity check between preview and real spend operations.
///
/// Returns true if both operations produce the same result.
/// Returns false if they differ, printing the policy and request for debugging.
#[cfg(test)]
fn check_parity(policy: &Policy, request: &Request) -> bool {
    let preview_result = preview_spend(policy, request);
    let spend_result = spend(policy, request);

    if preview_result != spend_result {
        eprintln!("\n=== PARITY FAILURE ===");
        eprintln!("Policy: {:?}", policy);
        eprintln!("Request: {:?}", request);
        eprintln!("Preview result: {:?}", preview_result);
        eprintln!("Spend result: {:?}", spend_result);
        eprintln!("======================\n");
        false
    } else {
        true
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;

    /// Test that InvalidSignature takes precedence over all other rules.
    ///
    /// When signature is invalid AND multiple other rules would fail,
    /// we still return InvalidSignature because it's first in the precedence order.
    #[test]
    fn invalid_signature_precedes_all_other_rules() {
        let mut request = Request::default();
        request.signature_valid = false;
        // All other rules would also fail
        request.balance = 50;
        request.required_funds = 100;
        request.rate_limit_remaining = 0;
        request.params_valid = false;
        request.authorized = false;
        request.not_expired = false;
        request.state_conflict = true;
        request.internal_error = true;

        assert_eq!(
            validate_request(&request),
            Err(RejectReason::InvalidSignature)
        );

        // Verify all rules actually failed
        let all_failures = find_all_failures(&request);
        assert_eq!(
            all_failures,
            vec![
                RejectReason::InvalidSignature,
                RejectReason::InsufficientFunds,
                RejectReason::RateLimitExceeded,
                RejectReason::InvalidParameters,
                RejectReason::Unauthorized,
                RejectReason::Expired,
                RejectReason::Conflict,
                RejectReason::InternalError,
            ]
        );
    }

    /// Test that InsufficientFunds is returned when signature is valid
    /// but funds are insufficient (and potentially other rules also fail).
    ///
    /// This verifies InsufficientFunds comes after InvalidSignature
    /// but before RateLimitExceeded and below.
    #[test]
    fn insufficient_funds_precedes_lower_priority_rules() {
        let mut request = Request::default();
        request.signature_valid = true; // Pass first check
        request.balance = 100;
        request.required_funds = 200; // Fail this check
                                      // All lower-priority rules would also fail
        request.rate_limit_remaining = 0;
        request.params_valid = false;
        request.authorized = false;
        request.not_expired = false;
        request.state_conflict = true;
        request.internal_error = true;

        assert_eq!(
            validate_request(&request),
            Err(RejectReason::InsufficientFunds)
        );

        // Verify InsufficientFunds is first in the failure list
        let all_failures = find_all_failures(&request);
        assert_eq!(all_failures[0], RejectReason::InsufficientFunds);
    }

    /// Test that RateLimitExceeded is returned when signature and funds are OK
    /// but rate limit is exceeded (and potentially other rules also fail).
    ///
    /// This verifies RateLimitExceeded comes after InvalidSignature and
    /// InsufficientFunds but before InvalidParameters and below.
    #[test]
    fn rate_limit_exceeded_precedes_lower_priority_rules() {
        let mut request = Request::default();
        request.signature_valid = true;
        request.balance = 1000;
        request.required_funds = 100;
        request.rate_limit_remaining = 0; // Fail this check
                                          // All lower-priority rules would also fail
        request.params_valid = false;
        request.authorized = false;
        request.not_expired = false;
        request.state_conflict = true;
        request.internal_error = true;

        assert_eq!(
            validate_request(&request),
            Err(RejectReason::RateLimitExceeded)
        );

        let all_failures = find_all_failures(&request);
        assert_eq!(all_failures[0], RejectReason::RateLimitExceeded);
    }

    /// Test that InvalidParameters is returned when higher-priority rules pass
    /// but parameters are invalid (and potentially other rules also fail).
    ///
    /// This verifies InvalidParameters comes after rate limit checks
    /// but before Unauthorized and below.
    #[test]
    fn invalid_parameters_precedes_lower_priority_rules() {
        let mut request = Request::default();
        request.signature_valid = true;
        request.balance = 1000;
        request.required_funds = 100;
        request.rate_limit_remaining = 10;
        request.params_valid = false; // Fail this check
                                      // All lower-priority rules would also fail
        request.authorized = false;
        request.not_expired = false;
        request.state_conflict = true;
        request.internal_error = true;

        assert_eq!(
            validate_request(&request),
            Err(RejectReason::InvalidParameters)
        );

        let all_failures = find_all_failures(&request);
        assert_eq!(all_failures[0], RejectReason::InvalidParameters);
    }

    /// Test that Unauthorized is returned when higher-priority rules pass
    /// but the caller is not authorized (and potentially other rules also fail).
    ///
    /// This verifies Unauthorized comes after parameter validation
    /// but before Expired and below.
    #[test]
    fn unauthorized_precedes_lower_priority_rules() {
        let mut request = Request::default();
        request.signature_valid = true;
        request.balance = 1000;
        request.required_funds = 100;
        request.rate_limit_remaining = 10;
        request.params_valid = true;
        request.authorized = false; // Fail this check
                                    // All lower-priority rules would also fail
        request.not_expired = false;
        request.state_conflict = true;
        request.internal_error = true;

        assert_eq!(validate_request(&request), Err(RejectReason::Unauthorized));

        let all_failures = find_all_failures(&request);
        assert_eq!(all_failures[0], RejectReason::Unauthorized);
    }

    /// Test that Expired is returned when higher-priority rules pass
    /// but the request is expired (and potentially other rules also fail).
    ///
    /// This verifies Expired comes after authorization checks
    /// but before Conflict and InternalError.
    #[test]
    fn expired_precedes_lower_priority_rules() {
        let mut request = Request::default();
        request.signature_valid = true;
        request.balance = 1000;
        request.required_funds = 100;
        request.rate_limit_remaining = 10;
        request.params_valid = true;
        request.authorized = true;
        request.not_expired = false; // Fail this check
                                     // All lower-priority rules would also fail
        request.state_conflict = true;
        request.internal_error = true;

        assert_eq!(validate_request(&request), Err(RejectReason::Expired));

        let all_failures = find_all_failures(&request);
        assert_eq!(all_failures[0], RejectReason::Expired);
    }

    /// Test that Conflict is returned when higher-priority rules pass
    /// but there's a state conflict (and potentially InternalError also occurs).
    ///
    /// This verifies Conflict comes after expiration checks
    /// but before InternalError.
    #[test]
    fn conflict_precedes_internal_error() {
        let mut request = Request::default();
        request.signature_valid = true;
        request.balance = 1000;
        request.required_funds = 100;
        request.rate_limit_remaining = 10;
        request.params_valid = true;
        request.authorized = true;
        request.not_expired = true;
        request.state_conflict = true; // Fail this check
        request.internal_error = true;

        assert_eq!(validate_request(&request), Err(RejectReason::Conflict));

        let all_failures = find_all_failures(&request);
        assert_eq!(all_failures[0], RejectReason::Conflict);
    }

    /// Test that InternalError is returned when all other rules pass
    /// but an internal error occurs.
    ///
    /// This verifies InternalError is last in the precedence order.
    #[test]
    fn internal_error_is_lowest_priority() {
        let mut request = Request::default();
        request.signature_valid = true;
        request.balance = 1000;
        request.required_funds = 100;
        request.rate_limit_remaining = 10;
        request.params_valid = true;
        request.authorized = true;
        request.not_expired = true;
        request.state_conflict = false;
        request.internal_error = true;

        assert_eq!(validate_request(&request), Err(RejectReason::InternalError));

        let all_failures = find_all_failures(&request);
        assert_eq!(all_failures.last(), Some(&RejectReason::InternalError));
    }

    /// Test that a fully valid request passes all checks.
    #[test]
    fn valid_request_succeeds() {
        let mut request = Request::default();
        request.signature_valid = true;
        request.balance = 1000;
        request.required_funds = 100;
        request.rate_limit_remaining = 10;
        request.params_valid = true;
        request.authorized = true;
        request.not_expired = true;
        request.state_conflict = false;
        request.internal_error = false;

        assert_eq!(validate_request(&request), Ok(Response));
        assert!(find_all_failures(&request).is_empty());
    }

    /// Test each adjacent pair in the precedence order.
    ///
    /// For each pair (A, B) where A should come before B:
    /// - Set up a request where only A and B would fail
    /// - Verify A is returned (not B)
    #[test]
    fn adjacent_pair_ordering() {
        // InvalidSignature vs InsufficientFunds
        let mut req = Request::default();
        req.signature_valid = false;
        req.balance = 1000;
        req.required_funds = 100;
        assert_eq!(validate_request(&req), Err(RejectReason::InvalidSignature));

        // InsufficientFunds vs RateLimitExceeded
        let mut req = Request::default();
        req.signature_valid = true;
        req.balance = 100;
        req.required_funds = 200;
        req.rate_limit_remaining = 10;
        assert_eq!(validate_request(&req), Err(RejectReason::InsufficientFunds));

        // RateLimitExceeded vs InvalidParameters
        let mut req = Request::default();
        req.signature_valid = true;
        req.balance = 1000;
        req.required_funds = 100;
        req.rate_limit_remaining = 0;
        req.params_valid = true;
        assert_eq!(validate_request(&req), Err(RejectReason::RateLimitExceeded));

        // InvalidParameters vs Unauthorized
        let mut req = Request::default();
        req.signature_valid = true;
        req.balance = 1000;
        req.required_funds = 100;
        req.rate_limit_remaining = 10;
        req.params_valid = false;
        req.authorized = true;
        assert_eq!(validate_request(&req), Err(RejectReason::InvalidParameters));

        // Unauthorized vs Expired
        let mut req = Request::default();
        req.signature_valid = true;
        req.balance = 1000;
        req.required_funds = 100;
        req.rate_limit_remaining = 10;
        req.params_valid = true;
        req.authorized = false;
        req.not_expired = true;
        assert_eq!(validate_request(&req), Err(RejectReason::Unauthorized));

        // Expired vs Conflict
        let mut req = Request::default();
        req.signature_valid = true;
        req.balance = 1000;
        req.required_funds = 100;
        req.rate_limit_remaining = 10;
        req.params_valid = true;
        req.authorized = true;
        req.not_expired = false;
        req.state_conflict = false;
        assert_eq!(validate_request(&req), Err(RejectReason::Expired));

        // Conflict vs InternalError
        let mut req = Request::default();
        req.signature_valid = true;
        req.balance = 1000;
        req.required_funds = 100;
        req.rate_limit_remaining = 10;
        req.params_valid = true;
        req.authorized = true;
        req.not_expired = true;
        req.state_conflict = true;
        req.internal_error = false;
        assert_eq!(validate_request(&req), Err(RejectReason::Conflict));
    }

    /// Test that all 8 rules can fail simultaneously and InvalidSignature wins.
    #[test]
    fn all_rules_fail_simultaneously() {
        let mut request = Request::default();
        request.signature_valid = false;
        request.balance = 0;
        request.required_funds = 100;
        request.rate_limit_remaining = 0;
        request.params_valid = false;
        request.authorized = false;
        request.not_expired = false;
        request.state_conflict = true;
        request.internal_error = true;

        // Should return InvalidSignature (first in order)
        assert_eq!(
            validate_request(&request),
            Err(RejectReason::InvalidSignature)
        );

        // But find_all_failures should show all 8 failures
        let all_failures = find_all_failures(&request);
        assert_eq!(all_failures.len(), 8);
        assert_eq!(all_failures[0], RejectReason::InvalidSignature);
        assert_eq!(
            all_failures,
            vec![
                RejectReason::InvalidSignature,
                RejectReason::InsufficientFunds,
                RejectReason::RateLimitExceeded,
                RejectReason::InvalidParameters,
                RejectReason::Unauthorized,
                RejectReason::Expired,
                RejectReason::Conflict,
                RejectReason::InternalError,
            ]
        );
    }
}
