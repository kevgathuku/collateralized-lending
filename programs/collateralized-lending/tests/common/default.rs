#![allow(dead_code)]

use super::{loans::*, market::*, recovery::*};
use anchor_lang::system_program;
use anchor_spl::associated_token;
use solana_instruction::{AccountMeta, Instruction};
use solana_signer::Signer;

pub const ORACLE_PRICE: u64 = 125_000_000;
pub const SALE: u64 = 12_500_000_000;
pub const FLOOR: u64 = 11_875_000_000;

fn read(key: Pubkey) -> AccountMeta {
    AccountMeta::new_readonly(key, false)
}

fn write(key: Pubkey) -> AccountMeta {
    AccountMeta::new(key, false)
}

pub fn mark(fx: &RecoveryFixture, caller: Pubkey) -> Instruction {
    instruction(
        "mark_default",
        vec![
            AccountMeta::new_readonly(caller, true),
            read(fx.ids.market),
            write(fx.loan),
        ],
        &[],
    )
}

pub fn settle(fx: &RecoveryFixture, caller: Pubkey, minimum: u64) -> Instruction {
    let ids = fx.ids;
    instruction(
        "settle_default",
        vec![
            AccountMeta::new(caller, true),
            read(ids.market),
            write(fx.loan),
            write(fx.usdc_vault),
            read(ids.usdc_mint),
            read(CLASSIC_TOKEN_PROGRAM),
            read(fx.vault_authority),
            read(system_program::ID),
            read(associated_token::ID),
            read(ids.oracle),
            write(fx.collateral_vault),
            read(ids.collateral_mint),
            read(TOKEN_2022_PROGRAM),
            read(test_swap::ID),
            read(ids.venue),
            read(ids.venue_authority),
            write(ids.collateral_reserve),
            write(ids.usdc_reserve),
            read(fx.treasury),
            write(fx.treasury_usdc_ata),
        ],
        &minimum.to_le_bytes(),
    )
}

pub fn close_draft(market: Pubkey, request: Pubkey, payer: Pubkey, caller: Pubkey) -> Instruction {
    instruction(
        "close_resolved",
        vec![
            AccountMeta::new(caller, true),
            read(market),
            write(request),
            write(payer),
            read(system_program::ID),
            read(associated_token::ID),
        ],
        &[],
    )
}

pub fn close(fx: &RecoveryFixture, caller: Pubkey) -> Instruction {
    let borrower = fx.borrower.pubkey();
    let mut ix = close_draft(fx.ids.market, request(fx), borrower, caller);
    ix.accounts.extend([
        write(fx.loan),
        write(borrower),
        read(borrower),
        read(fx.vault_authority),
        write(fx.collateral_vault),
        read(fx.ids.collateral_mint),
        read(TOKEN_2022_PROGRAM),
        write(fx.borrower_collateral_ata),
        write(borrower),
    ]);
    if fx.svm.get_account(&fx.usdc_vault).is_some() {
        ix.accounts.extend([
            write(fx.usdc_vault),
            read(fx.ids.usdc_mint),
            read(CLASSIC_TOKEN_PROGRAM),
            write(fx.borrower_usdc_ata),
            write(fx.lender.pubkey()),
        ]);
    }
    ix
}

pub fn request(fx: &RecoveryFixture) -> Pubkey {
    request_pda(fx.ids.market, 0).0
}

pub fn execute(
    fx: &mut RecoveryFixture,
    actor: RecoveryActor,
    ix: Instruction,
) -> Result<(), String> {
    let signer = match actor {
        RecoveryActor::Borrower => &fx.borrower,
        RecoveryActor::Lender => &fx.lender,
        RecoveryActor::Outsider => &fx.admin,
    };
    send(&mut fx.svm, signer, &[signer], ix)
}

pub fn time(fx: &mut RecoveryFixture, offset: i64) {
    let mut clock = read_clock(&fx.svm);
    clock.unix_timestamp = fx.deadline + offset;
    set_clock(&mut fx.svm, &clock);
}

pub fn price(fx: &mut RecoveryFixture, oracle_price: u64, venue_price: u64) {
    let ids = fx.ids;
    let operator = fx.admin.pubkey();
    let mut ix = instruction(
        "set_price",
        vec![AccountMeta::new_readonly(operator, true), write(ids.venue)],
        &venue_price.to_le_bytes(),
    );
    ix.program_id = test_swap::ID;
    execute(fx, RecoveryActor::Outsider, ix).unwrap();
    let ix = refresh_oracle_ix(ids.market, ids.oracle, operator, oracle_price, 0);
    execute(fx, RecoveryActor::Outsider, ix).unwrap();
}

pub fn inventory(fx: &mut RecoveryFixture, units: u64) {
    mint_to(
        &mut fx.svm,
        &fx.admin,
        &fx.ids.usdc_mint,
        &fx.ids.usdc_reserve,
        &fx.admin,
        units,
        CLASSIC_TOKEN_PROGRAM,
    );
}

pub fn snapshot(fx: &RecoveryFixture) -> (RecoverySnapshot, Vec<Option<solana_account::Account>>) {
    let ids = fx.ids;
    (
        fx.snapshot(),
        [
            request(fx),
            ids.venue,
            ids.collateral_reserve,
            ids.usdc_reserve,
        ]
        .iter()
        .map(|key| fx.svm.get_account(key))
        .collect(),
    )
}

pub fn reject(fx: &mut RecoveryFixture, actor: RecoveryActor, ix: Instruction, error: &str) {
    let before = snapshot(fx);
    let result = execute(fx, actor, ix);
    assert!(
        result.as_ref().is_err_and(|e| e.contains(error)),
        "{result:?}"
    );
    assert_eq!(snapshot(fx), before);
}

pub fn frozen(fx: &mut RecoveryFixture, address: Pubkey, freeze: bool) {
    let mut account = fx.svm.get_account(&address).unwrap();
    account.data[108] = if freeze { 2 } else { 1 };
    fx.svm.set_account(address, account).unwrap();
}
