//! Storage layout for the Bridle policy contract.
//!
//! Every ledger key and its accessor lives here so the rest of the
//! contract reasons about "the owner" or "the policy" as plain values,
//! never as raw storage calls. This is also the one file that needs to
//! change if the storage layout is ever extended — see the comments
//! below for the extension points that were deliberately left in place
//! for that (multi-agent sets, category tags, future per-token policies).
//!
//! Everything here uses *instance* storage. Bridle's entire state — one
//! owner, a handful of agents, one policy, an allowlist of at most a few
//! dozen merchants, one running total — is small, bounded, and touched on
//! (almost) every call, which is exactly the profile instance storage is
//! for. There's no per-user or unboundedly-growing data that would call
//! for persistent/temporary storage tiers.
//!
//! ## Keeping the instance alive (TTL)
//!
//! Soroban ledger entries have a time-to-live measured in ledgers. When
//! the contract instance's TTL runs out it is archived, and the
//! guardrails (including the owner's kill switch) can't be used until
//! someone restores it and pays for that. For a safety contract that is
//! not acceptable, so every state-changing entry point calls [`bump`],
//! and anyone can top the TTL up through the auth-free `extend_ttl`
//! entry point (for example from a keeper job). `instance().extend_ttl`
//! extends the contract *code* entry as well, so one call keeps both the
//! wasm and the state alive.
//!
//! Ledger math, assuming the ~5 s Stellar ledger close time:
//! `86_400 s / 5 s = 17_280` ledgers per day.
//!
//! - [`INSTANCE_EXTEND_TO`] = 30 days = 518_400 ledgers. Far below the
//!   network's `max_entry_ttl`, which caps how far any extension can go.
//! - [`INSTANCE_BUMP_THRESHOLD`] = 15 days = 259_200 ledgers. A normal
//!   call only pays for an extension once the TTL has dropped below this,
//!   so a contract in daily use is extended about twice a month rather
//!   than on every spend.

use soroban_sdk::{contracttype, panic_with_error, Address, Env, Map, Symbol, Vec};

use crate::errors::Error;

/// Persistent storage key names are part of the on-chain data layout.
/// Never rename or reorder existing variants; append new keys at the end.
#[contracttype]
pub enum DataKey {
    /// The human who controls policy. Set once in `initialize`, changed
    /// only through the two-step `transfer_ownership` / `accept_ownership`
    /// flow.
    Owner,
    /// An ownership transfer that has been proposed but not yet accepted.
    /// Absent when no transfer is pending. Holds a [`PendingOwnership`]
    /// (proposed owner plus expiry ledger) since v0.2.0; v0.1.0 stored a
    /// bare `Address` here. There is no in-place upgrade path between the
    /// two, so v0.2.0 is a fresh deployment.
    PendingOwner,
    /// Addresses allowed to *request* spends via `check_and_record_spend`.
    /// A `Vec<Address>` rather than a single `Address` because the spec
    /// for this contract allows "an agent address (or set of addresses)" —
    /// a small, owner-managed set covers that without needing a storage
    /// migration later. This is not multi-tenant/multi-org support (that's
    /// explicitly out of scope for v1) — every agent in the set shares the
    /// one policy below.
    Agents,
    /// The spend policy: governed token, daily cap, per-call max, kill
    /// switch.
    Policy,
    /// Approved destinations, each tagged with a category. Stored as a
    /// `Vec` (not a `Map`) so the full list can be handed to a dashboard
    /// in one read; the expected size — tens of merchants an agent is
    /// allowed to pay — makes whole-list add/remove cheap enough that a
    /// `Map`'s per-key storage overhead isn't worth it.
    Allowlist,
    /// Running total for the current calendar day, plus the timestamp of
    /// the day it belongs to.
    SpendState,
    /// Ledgers a loosening change must wait before it can take effect.
    /// Absent means 0: loosening applies immediately, which is the
    /// behaviour of every earlier revision. See [`ChangeKind`].
    LoosenDelay,
    /// Loosening changes that are queued but not yet applied
    /// (`Vec<PendingChange>`). Absent when nothing is queued.
    PendingChanges,
    /// The id the next queued change will get. Ids are never reused.
    NextChangeId,
    /// The guardian: an address that can only turn the kill switch on.
    /// Absent when no guardian is set. See `docs/GUARDIAN_DESIGN.md`.
    Guardian,
    /// Registered agents the owner has paused. Absent when none are.
    PausedAgents,
    /// Optional per-agent daily spend caps, keyed by agent `Address`.
    /// Agents without an entry are governed only by the global `daily_cap`.
    AgentDailyCaps,
    /// Per-agent running spend totals for the current calendar day, keyed
    /// by agent `Address`.
    AgentSpendStates,
    /// Minimum ledgers between one agent's approved spends. Absent or 0 = off.
    MinSpendGap,
    /// Ledger sequence of an agent's last approved spend.
    LastSpend(Address),
}

/// A destination the owner has approved, tagged with a category.
///
/// The `category` field is **reserved, not enforced in v0.x**: only
/// *membership* in the allowlist is checked. It's captured on every entry now
/// so a future category-based rule (e.g. "cap spend to `data` vendors at
/// X/day separately from `compute`") can be added by reading data that
/// already exists, instead of requiring every existing allowlist entry to
/// be re-tagged in a migration. `general` is the default category for
/// callers that don't care about tagging yet.
#[contracttype]
#[derive(Clone)]
pub struct AllowlistEntry {
    pub destination: Address,
    pub category: Symbol,
}

/// Spend caps and the kill switch. One `Policy` governs one token — see
/// the module doc on `DataKey::Policy` for why, and the README for how a
/// per-token map could replace this without breaking the single-token
/// case.
#[contracttype]
#[derive(Clone)]
pub struct Policy {
    /// The SEP-41 token contract this policy's caps are denominated in.
    /// `check_and_record_spend` rejects any call naming a different
    /// token — see `RejectReason::WrongToken`.
    pub token: Address,
    /// Maximum total `token` spend allowed within one calendar day.
    pub daily_cap: i128,
    /// Maximum amount allowed in a single `check_and_record_spend` call,
    /// independent of how much daily budget remains.
    pub per_call_max: i128,
    /// When `true`, `check_and_record_spend` rejects every request
    /// regardless of any other policy field. The owner's emergency stop.
    pub kill_switch: bool,
}

/// Running spend total for "today", where "today" is a UTC calendar day
/// (`unix_timestamp / 86400`). Rolling over to a new day is handled lazily
/// — see `crate::policy::effective_spend_state` — so this struct can
/// legitimately describe a day that has already ended; nothing reads it
/// without first checking `period_start` against the current day.
#[contracttype]
#[derive(Clone)]
pub struct SpendState {
    /// Unix timestamp (seconds) of 00:00:00 UTC on the day `spent_today`
    /// was accumulated for.
    pub period_start: u64,
    /// Total spent so far within `period_start`'s calendar day.
    pub spent_today: i128,
}

/// Maximum number of allowlisted destinations.
///
/// The allowlist and agent set live inside the single instance ledger
/// entry, which is loaded on every call and rewritten on every approved
/// spend. Measured against the release wasm (`cost_report` test, numbers
/// in `docs/COSTS.md`), each allowlist entry adds ~108 bytes to that entry
/// and ~22k instructions to a worst-case spend. The network caps one
/// contract data entry at 65,536 bytes (testnet config read 2026-12-04),
/// so a few hundred entries would make every write, including the kill
/// switch, fail. 50 keeps a worst-case instance (50 destinations,
/// 10 agents) at ~6.3 KB and ~1.9M instructions, under 10% of the entry
/// limit and under 0.5% of the 400M per-transaction instruction limit.
pub const MAX_ALLOWLIST_ENTRIES: u32 = 50;

/// Maximum number of registered agents. Same reasoning as
/// [`MAX_ALLOWLIST_ENTRIES`]; an agent costs about the same as an
/// allowlist entry, and Bridle's model is one owner with a small agent set.
pub const MAX_AGENTS: u32 = 10;

/// Approximate ledgers per day at a ~5 second close time.
pub const LEDGERS_PER_DAY: u32 = 17_280;
/// How long a proposed ownership transfer stays claimable: 7 days of
/// ledgers (120,960). Long enough for a human to accept from a hardware
/// wallet; short enough that a forgotten proposal doesn't stay live.
pub const OWNERSHIP_TRANSFER_EXPIRY_LEDGERS: u32 = 7 * LEDGERS_PER_DAY;

/// A proposed, not yet accepted, ownership transfer.
#[contracttype]
#[derive(Clone)]
pub struct PendingOwnership {
    pub new_owner: Address,
    /// Last ledger sequence at which `accept_ownership` succeeds.
    pub expires_at_ledger: u32,
}
/// TTL, in ledgers, that the instance and code are extended to.
pub const INSTANCE_EXTEND_TO: u32 = 30 * LEDGERS_PER_DAY;
/// Remaining TTL, in ledgers, below which a call triggers an extension.
pub const INSTANCE_BUMP_THRESHOLD: u32 = 15 * LEDGERS_PER_DAY;

/// Extend the instance (and code) TTL to [`INSTANCE_EXTEND_TO`] if it has
/// fallen below [`INSTANCE_BUMP_THRESHOLD`]. Called from every
/// state-changing entry point.
pub fn bump(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_BUMP_THRESHOLD, INSTANCE_EXTEND_TO);
}

/// Extend the instance (and code) TTL to [`INSTANCE_EXTEND_TO`] whenever
/// it is below that. Used by the public keeper entry point.
pub fn bump_full(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_EXTEND_TO, INSTANCE_EXTEND_TO);
}

pub fn require_initialized(env: &Env) {
    if !env.storage().instance().has(&DataKey::Owner) {
        panic_with_not_initialized(env);
    }
}

fn panic_with_not_initialized(env: &Env) -> ! {
    panic_with_error!(env, Error::NotInitialized)
}

pub fn get_owner(env: &Env) -> Address {
    env.storage()
        .instance()
        .get(&DataKey::Owner)
        .unwrap_or_else(|| panic_with_not_initialized(env))
}

pub fn set_owner(env: &Env, owner: &Address) {
    env.storage().instance().set(&DataKey::Owner, owner);
}

pub fn get_pending_owner(env: &Env) -> Option<PendingOwnership> {
    env.storage().instance().get(&DataKey::PendingOwner)
}

pub fn set_pending_owner(env: &Env, pending: &PendingOwnership) {
    env.storage()
        .instance()
        .set(&DataKey::PendingOwner, pending);
}

pub fn clear_pending_owner(env: &Env) {
    env.storage().instance().remove(&DataKey::PendingOwner);
}

pub fn get_agents(env: &Env) -> Vec<Address> {
    env.storage()
        .instance()
        .get(&DataKey::Agents)
        .unwrap_or_else(|| Vec::new(env))
}

pub fn set_agents(env: &Env, agents: &Vec<Address>) {
    env.storage().instance().set(&DataKey::Agents, agents);
}

pub fn get_paused_agents(env: &Env) -> Vec<Address> {
    env.storage()
        .instance()
        .get(&DataKey::PausedAgents)
        .unwrap_or_else(|| Vec::new(env))
}

pub fn set_paused_agents(env: &Env, agents: &Vec<Address>) {
    env.storage().instance().set(&DataKey::PausedAgents, agents);
}

pub fn get_policy(env: &Env) -> Policy {
    env.storage()
        .instance()
        .get(&DataKey::Policy)
        .unwrap_or_else(|| panic_with_not_initialized(env))
}

pub fn set_policy(env: &Env, policy: &Policy) {
    env.storage().instance().set(&DataKey::Policy, policy);
}

pub fn get_allowlist(env: &Env) -> Vec<AllowlistEntry> {
    env.storage()
        .instance()
        .get(&DataKey::Allowlist)
        .unwrap_or_else(|| Vec::new(env))
}

pub fn set_allowlist(env: &Env, allowlist: &Vec<AllowlistEntry>) {
    env.storage().instance().set(&DataKey::Allowlist, allowlist);
}

pub fn get_spend_state(env: &Env) -> SpendState {
    env.storage()
        .instance()
        .get(&DataKey::SpendState)
        .unwrap_or(SpendState {
            period_start: 0,
            spent_today: 0,
        })
}

pub fn set_spend_state(env: &Env, state: &SpendState) {
    env.storage().instance().set(&DataKey::SpendState, state);
}

/// Longest delay the owner can configure for loosening changes: 30 days
/// of ledgers. A longer delay would also delay the owner's own legitimate
/// changes beyond what the instance TTL comfortably covers.
pub const MAX_LOOSEN_DELAY_LEDGERS: u32 = 30 * LEDGERS_PER_DAY;

/// Maximum number of queued loosening changes. The queue lives in the
/// instance entry like the allowlist, so it is bounded for the same reason
/// (see [`MAX_ALLOWLIST_ENTRIES`]).
pub const MAX_PENDING_CHANGES: u32 = 20;

/// A policy change that makes the guardrails looser and therefore waits
/// for the loosening delay before it takes effect. Tightening changes
/// (lowering a cap, removing an agent or a destination, raising the
/// delay) never use this type: they apply immediately.
#[contracttype]
#[derive(Clone)]
pub enum ChangeKind {
    /// Raise the daily cap to this value.
    DailyCap(i128),
    /// Raise the per-call maximum to this value.
    PerCallMax(i128),
    /// Register this agent.
    AddAgent(Address),
    /// Approve this destination.
    AddAllowlistEntry(AllowlistEntry),
    /// Lower the loosening delay to this value (a shorter delay is itself
    /// a loosening, so it waits out the current delay).
    LoosenDelay(u32),
}

/// A queued loosening change.
#[contracttype]
#[derive(Clone)]
pub struct PendingChange {
    /// Handle for `apply_pending_change` and `cancel_pending_change`.
    pub id: u32,
    pub kind: ChangeKind,
    /// Ledger sequence at which the change was queued.
    pub queued_at_ledger: u32,
    /// First ledger sequence at which `apply_pending_change` succeeds.
    pub effective_at_ledger: u32,
}

/// The configured loosening delay in ledgers; 0 when never set.
pub fn get_loosen_delay(env: &Env) -> u32 {
    env.storage()
        .instance()
        .get(&DataKey::LoosenDelay)
        .unwrap_or(0)
}

pub fn set_loosen_delay(env: &Env, delay: u32) {
    env.storage().instance().set(&DataKey::LoosenDelay, &delay);
}

pub fn get_pending_changes(env: &Env) -> Vec<PendingChange> {
    env.storage()
        .instance()
        .get(&DataKey::PendingChanges)
        .unwrap_or_else(|| Vec::new(env))
}

pub fn set_pending_changes(env: &Env, changes: &Vec<PendingChange>) {
    env.storage()
        .instance()
        .set(&DataKey::PendingChanges, changes);
}

/// Hand out the next change id and advance the counter.
pub fn next_change_id(env: &Env) -> u32 {
    let id: u32 = env
        .storage()
        .instance()
        .get(&DataKey::NextChangeId)
        .unwrap_or(0);
    env.storage()
        .instance()
        .set(&DataKey::NextChangeId, &id.saturating_add(1));
    id
}

pub fn get_guardian(env: &Env) -> Option<Address> {
    env.storage().instance().get(&DataKey::Guardian)
}

pub fn set_guardian(env: &Env, guardian: &Address) {
    env.storage().instance().set(&DataKey::Guardian, guardian);
}

pub fn clear_guardian(env: &Env) {
    env.storage().instance().remove(&DataKey::Guardian);
}

pub fn get_agent_daily_caps(env: &Env) -> Map<Address, i128> {
    env.storage()
        .instance()
        .get(&DataKey::AgentDailyCaps)
        .unwrap_or_else(|| Map::new(env))
}

pub fn get_agent_daily_cap(env: &Env, agent: &Address) -> Option<i128> {
    get_agent_daily_caps(env).get(agent.clone())
}

pub fn set_agent_daily_cap(env: &Env, agent: &Address, cap: i128) {
    let mut caps = get_agent_daily_caps(env);
    caps.set(agent.clone(), cap);
    env.storage()
        .instance()
        .set(&DataKey::AgentDailyCaps, &caps);
}

pub fn remove_agent_daily_cap(env: &Env, agent: &Address) {
    let mut caps = get_agent_daily_caps(env);
    if caps.contains_key(agent.clone()) {
        caps.remove(agent.clone());
        env.storage()
            .instance()
            .set(&DataKey::AgentDailyCaps, &caps);
    }
}

pub fn get_agent_spend_states(env: &Env) -> Map<Address, SpendState> {
    env.storage()
        .instance()
        .get(&DataKey::AgentSpendStates)
        .unwrap_or_else(|| Map::new(env))
}

pub fn get_agent_spend_state(env: &Env, agent: &Address) -> SpendState {
    get_agent_spend_states(env)
        .get(agent.clone())
        .unwrap_or(SpendState {
            period_start: 0,
            spent_today: 0,
        })
}

pub fn set_agent_spend_state(env: &Env, agent: &Address, state: &SpendState) {
    let mut states = get_agent_spend_states(env);
    states.set(agent.clone(), state.clone());
    env.storage()
        .instance()
        .set(&DataKey::AgentSpendStates, &states);
}

pub fn remove_agent_spend_state(env: &Env, agent: &Address) {
    let mut states = get_agent_spend_states(env);
    if states.contains_key(agent.clone()) {
        states.remove(agent.clone());
        env.storage()
            .instance()
            .set(&DataKey::AgentSpendStates, &states);
    }
}

pub fn get_min_gap(env: &Env) -> u32 {
    env.storage()
        .instance()
        .get(&DataKey::MinSpendGap)
        .unwrap_or(0)
}

pub fn get_last_spend(env: &Env, agent: &Address) -> Option<u32> {
    env.storage()
        .instance()
        .get(&DataKey::LastSpend(agent.clone()))
}

pub fn set_last_spend(env: &Env, agent: &Address, ledger: u32) {
    env.storage()
        .instance()
        .set(&DataKey::LastSpend(agent.clone()), &ledger);
}

pub fn clear_last_spend(env: &Env, agent: &Address) {
    env.storage()
        .instance()
        .remove(&DataKey::LastSpend(agent.clone()));
}
