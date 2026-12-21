#![cfg(test)]

use soroban_sdk::{
    testutils::{Address as _, Ledger},
    Address, Env,
};

use crate::{BridleContract, BridleContractClient, ContractError};

#[test]
fn test_ownership_transfer_succeeds_before_and_at_exact_expiry_ledger() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(BridleContract, ());
    let client = BridleContractClient::new(&env, &contract_id);

    let owner = Address::generate(&env);
    let pending_owner = Address::generate(&env);

    env.ledger().with_mut(|li| {
        li.sequence_number = 100;
    });

    client.initialize(&owner);

    let ttl_ledgers: u32 = 50;
    let expires_at_ledger: u32 = 150;
    client.transfer_ownership(&owner, &pending_owner, &ttl_ledgers);

    // 1. At `expires_at_ledger - 1` (ledger 149): old owner still retains rights, transfer is valid
    env.ledger().with_mut(|li| {
        li.sequence_number = expires_at_ledger - 1;
    });
    assert_eq!(client.get_owner(), owner);

    // 2. At exact boundary `expires_at_ledger` (ledger 150): acceptance is still inclusive and succeeds
    env.ledger().with_mut(|li| {
        li.sequence_number = expires_at_ledger;
    });
    assert_eq!(client.get_owner(), owner);

    client.accept_ownership(&pending_owner);
    assert_eq!(client.get_owner(), pending_owner);
}

#[test]
fn test_ownership_transfer_at_exact_minus_one_succeeds() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(BridleContract, ());
    let client = BridleContractClient::new(&env, &contract_id);

    let owner = Address::generate(&env);
    let pending_owner = Address::generate(&env);

    env.ledger().with_mut(|li| {
        li.sequence_number = 200;
    });

    client.initialize(&owner);
    client.transfer_ownership(&owner, &pending_owner, &25); // expires_at_ledger = 225

    env.ledger().with_mut(|li| {
        li.sequence_number = 224; // expires_at_ledger - 1
    });

    assert_eq!(client.get_owner(), owner);
    client.accept_ownership(&pending_owner);
    assert_eq!(client.get_owner(), pending_owner);
}

#[test]
fn test_ownership_transfer_expires_at_plus_one_and_preserves_old_owner_rights() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(BridleContract, ());
    let client = BridleContractClient::new(&env, &contract_id);

    let owner = Address::generate(&env);
    let pending_owner = Address::generate(&env);

    env.ledger().with_mut(|li| {
        li.sequence_number = 100;
    });

    client.initialize(&owner);

    let ttl_ledgers: u32 = 50;
    let expires_at_ledger: u32 = 150;
    client.transfer_ownership(&owner, &pending_owner, &ttl_ledgers);

    // At `expires_at_ledger + 1` (ledger 151): pending transfer is expired
    env.ledger().with_mut(|li| {
        li.sequence_number = expires_at_ledger + 1;
    });

    let res = client.try_accept_ownership(&pending_owner);
    assert_eq!(res, Err(Ok(ContractError::PendingOwnerExpired)));

    // Old owner retains full ownership and administrative rights after expiry
    assert_eq!(client.get_owner(), owner);

    let replacement_owner = Address::generate(&env);
    client.transfer_ownership(&owner, &replacement_owner, &10);
    client.accept_ownership(&replacement_owner);
    assert_eq!(client.get_owner(), replacement_owner);
}
