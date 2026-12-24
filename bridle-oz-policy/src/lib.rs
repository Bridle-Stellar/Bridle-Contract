//! # Prototype: Bridle rules as an OpenZeppelin smart-account `Policy`
//!
//! Implements the `Policy` trait from `stellar-accounts` 0.8.0
//! (<https://github.com/OpenZeppelin/stellar-contracts/blob/main/packages/accounts/src/policies/mod.rs>)
//! with the trait names, argument lists and types copied from that source.
//! The shape follows OpenZeppelin's own `recipient-guard-policy` example
//! (<https://github.com/OpenZeppelin/stellar-contracts/tree/main/examples/multisig-smart-account/recipient-guard-policy>).
//!
//! It ports only the rules that map one to one:
//! - governed token: the context rule must be `CallContract(token)`,
//! - per-call maximum,
//! - kill switch.
//!
//! The daily cap, the destination allowlist and the agent set are **not**
//! ported. See `docs/OZ_POLICY_DESIGN.md` and this crate's `README.md` for
//! the gaps. State is keyed by `(smart_account, context_rule_id)`, so one
//! deployed policy can serve many accounts.
#![no_std]

use soroban_sdk::{
    auth::{Context, ContractContext},
    contract, contracterror, contractimpl, contracttype, panic_with_error, symbol_short, Address,
    Env, TryFromVal, Val, Vec,
};
use stellar_accounts::{
    policies::Policy,
    smart_account::{ContextRule, ContextRuleType, Signer},
};

/// Installation parameters for one `(smart_account, context_rule)` pair.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BridleParams {
    /// Largest single transfer, in the token's smallest unit. Must be positive.
    pub per_call_max: i128,
    /// When true, every transfer is refused.
    pub kill_switch: bool,
}

#[contracttype]
pub enum Key {
    Params(Address, u32),
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum BridleOzError {
    NotInstalled = 1,
    AlreadyInstalled = 2,
    OnlyCallContractAllowed = 3,
    NotAllowed = 4,
    InvalidAmount = 5,
    KillSwitchActive = 6,
    ExceedsPerCallMax = 7,
}

fn load(e: &Env, rule_id: u32, account: &Address) -> BridleParams {
    e.storage()
        .persistent()
        .get(&Key::Params(account.clone(), rule_id))
        .unwrap_or_else(|| panic_with_error!(e, BridleOzError::NotInstalled))
}

fn decode_arg<T: TryFromVal<Env, Val>>(e: &Env, args: &Vec<Val>, index: u32) -> T {
    args.get(index)
        .and_then(|v| T::try_from_val(e, &v).ok())
        .unwrap_or_else(|| panic_with_error!(e, BridleOzError::NotAllowed))
}

#[contract]
pub struct BridleOzPolicy;

#[contractimpl]
impl Policy for BridleOzPolicy {
    type AccountParams = BridleParams;

    /// Admit only a `transfer` of the rule's token that is within the per-call
    /// maximum and not blocked by the kill switch. Panics to deny, because
    /// that is how a policy denies (see the design doc on lost rejection events).
    fn enforce(
        e: &Env,
        context: Context,
        authenticated_signers: Vec<Signer>,
        context_rule: ContextRule,
        smart_account: Address,
    ) {
        smart_account.require_auth();
        if authenticated_signers.is_empty() {
            panic_with_error!(e, BridleOzError::NotAllowed)
        }
        let params = load(e, context_rule.id, &smart_account);

        let ContextRuleType::CallContract(token) = &context_rule.context_type else {
            panic_with_error!(e, BridleOzError::NotAllowed)
        };
        let Context::Contract(ContractContext { contract, fn_name, args }) = &context else {
            panic_with_error!(e, BridleOzError::NotAllowed)
        };
        if contract != token || fn_name != &symbol_short!("transfer") || args.len() != 3 {
            panic_with_error!(e, BridleOzError::NotAllowed)
        }
        let from: Address = decode_arg(e, args, 0);
        if from != smart_account {
            panic_with_error!(e, BridleOzError::NotAllowed)
        }
        let amount: i128 = decode_arg(e, args, 2);
        if amount <= 0 {
            panic_with_error!(e, BridleOzError::InvalidAmount)
        }
        if params.kill_switch {
            panic_with_error!(e, BridleOzError::KillSwitchActive)
        }
        if amount > params.per_call_max {
            panic_with_error!(e, BridleOzError::ExceedsPerCallMax)
        }
    }

    fn install(
        e: &Env,
        install_params: Self::AccountParams,
        context_rule: ContextRule,
        smart_account: Address,
    ) {
        smart_account.require_auth();
        if !matches!(context_rule.context_type, ContextRuleType::CallContract(_)) {
            panic_with_error!(e, BridleOzError::OnlyCallContractAllowed)
        }
        if install_params.per_call_max <= 0 {
            panic_with_error!(e, BridleOzError::InvalidAmount)
        }
        let key = Key::Params(smart_account, context_rule.id);
        if e.storage().persistent().has(&key) {
            panic_with_error!(e, BridleOzError::AlreadyInstalled)
        }
        e.storage().persistent().set(&key, &install_params);
    }

    fn uninstall(e: &Env, context_rule: ContextRule, smart_account: Address) {
        smart_account.require_auth();
        let key = Key::Params(smart_account, context_rule.id);
        if !e.storage().persistent().has(&key) {
            panic_with_error!(e, BridleOzError::NotInstalled)
        }
        e.storage().persistent().remove(&key);
    }
}

#[contractimpl]
impl BridleOzPolicy {
    /// Turn the kill switch on or off for one `(smart_account, rule)` pair.
    /// Authorized by the smart account itself, which replaces Bridle's owner.
    pub fn set_kill_switch(e: &Env, active: bool, context_rule_id: u32, smart_account: Address) {
        smart_account.require_auth();
        let mut params = load(e, context_rule_id, &smart_account);
        params.kill_switch = active;
        e.storage().persistent().set(&Key::Params(smart_account, context_rule_id), &params);
    }

    pub fn get_params(e: &Env, context_rule_id: u32, smart_account: Address) -> BridleParams {
        load(e, context_rule_id, &smart_account)
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use soroban_sdk::{testutils::Address as _, IntoVal, String};

    struct Fixture {
        env: Env,
        policy: Address,
        account: Address,
        token: Address,
        rule: ContextRule,
        signers: Vec<Signer>,
    }

    fn setup(per_call_max: i128) -> Fixture {
        let env = Env::default();
        env.mock_all_auths();
        let policy = env.register(BridleOzPolicy, ());
        let account = Address::generate(&env);
        let token = Address::generate(&env);
        let agent = Address::generate(&env);
        let signer = Signer::Delegated(agent);
        let mut signers = Vec::new(&env);
        signers.push_back(signer);
        let rule = ContextRule {
            id: 1,
            context_type: ContextRuleType::CallContract(token.clone()),
            name: String::from_str(&env, "bridle"),
            signers: signers.clone(),
            signer_ids: Vec::new(&env),
            policies: Vec::new(&env),
            policy_ids: Vec::new(&env),
            valid_until: None,
        };
        env.as_contract(&policy, || {
            <BridleOzPolicy as Policy>::install(
                &env,
                BridleParams { per_call_max, kill_switch: false },
                rule.clone(),
                account.clone(),
            );
        });
        Fixture { env, policy, account, token, rule, signers }
    }

    fn transfer(f: &Fixture, amount: i128) -> Context {
        let mut args: Vec<Val> = Vec::new(&f.env);
        args.push_back(f.account.clone().into_val(&f.env));
        args.push_back(Address::generate(&f.env).into_val(&f.env));
        args.push_back(amount.into_val(&f.env));
        Context::Contract(ContractContext {
            contract: f.token.clone(),
            fn_name: symbol_short!("transfer"),
            args,
        })
    }

    fn enforce(f: &Fixture, context: Context) {
        f.env.as_contract(&f.policy, || {
            <BridleOzPolicy as Policy>::enforce(
                &f.env,
                context,
                f.signers.clone(),
                f.rule.clone(),
                f.account.clone(),
            );
        });
    }

    #[test]
    fn admits_a_transfer_within_the_per_call_max() {
        let f = setup(100);
        enforce(&f, transfer(&f, 100));
    }

    #[test]
    #[should_panic(expected = "Error(Contract, #7)")]
    fn refuses_a_transfer_over_the_per_call_max() {
        let f = setup(100);
        enforce(&f, transfer(&f, 101));
    }

    #[test]
    #[should_panic(expected = "Error(Contract, #6)")]
    fn kill_switch_refuses_every_transfer() {
        let f = setup(100);
        f.env.as_contract(&f.policy, || {
            BridleOzPolicy::set_kill_switch(&f.env, true, 1, f.account.clone());
        });
        enforce(&f, transfer(&f, 1));
    }

    #[test]
    #[should_panic(expected = "Error(Contract, #4)")]
    fn refuses_a_call_that_is_not_a_transfer() {
        let f = setup(100);
        let context = Context::Contract(ContractContext {
            contract: f.token.clone(),
            fn_name: symbol_short!("approve"),
            args: Vec::new(&f.env),
        });
        enforce(&f, context);
    }
}
