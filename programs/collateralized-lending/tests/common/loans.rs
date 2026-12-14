//! LiteSVM fixtures, wire builders and layout mirrors for IX-04/05/07/08/09.
//! Mirrors are independent of program types so layout regressions fail loudly.
#![allow(dead_code)]

use anchor_lang::{AnchorDeserialize, AnchorSerialize};
use collateralized_lending::TermsV1;
use litesvm::LiteSVM;
use solana_instruction::{AccountMeta, Instruction};
use solana_keypair::Keypair;
use solana_signer::Signer;

use super::market::*;

pub use anchor_lang::prelude::{pubkey, Pubkey};

pub const RENT_SYSVAR: Pubkey = pubkey!("SysvarRent111111111111111111111111111111111");

pub const REQUEST_SEED: &[u8] = b"request";
pub const LOAN_SEED: &[u8] = b"loan";
pub const VAULT_AUTHORITY_SEED: &[u8] = b"vault_authority";
pub const COLLATERAL_VAULT_SEED: &[u8] = b"collateral_vault";
pub const USDC_VAULT_SEED: &[u8] = b"usdc_vault";
pub const RECEIPT_SEED: &[u8] = b"receipt";

/// Spec allocation summary: 8-byte discriminator + 166 Borsh bytes.
pub const REQUEST_ACCOUNT_BYTES: usize = 174;
/// Spec allocation summary: 8-byte discriminator + 521 Borsh bytes.
pub const LOAN_ACCOUNT_BYTES: usize = 529;

#[derive(AnchorDeserialize, AnchorSerialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestStatusBytes {
    Open,
    Accepted,
    Cancelled,
}

#[derive(AnchorDeserialize, AnchorSerialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoanStateBytes {
    Accepted,
    Funded,
    Active,
    Repaid,
    Defaulted,
    Liquidated,
    Cancelled,
    Refunded,
    Settled,
}

#[derive(AnchorDeserialize, AnchorSerialize, Clone, Debug, PartialEq, Eq)]
pub struct RequestBytes {
    pub schema_version: u8,
    pub market: Pubkey,
    pub borrower: Pubkey,
    pub request_id: u64,
    pub collateral_amount: u64,
    pub principal: u64,
    pub term_rate_bps: u16,
    pub duration_seconds: u64,
    pub loan: Option<Pubkey>,
    pub rent_payer: Pubkey,
    pub status: RequestStatusBytes,
    pub bump: u8,
}

#[derive(AnchorDeserialize, AnchorSerialize, Clone, Debug, PartialEq, Eq)]
pub struct LoanBytes {
    pub schema_version: u8,
    pub market: Pubkey,
    pub request: Pubkey,
    pub borrower: Pubkey,
    pub original_lender: Option<Pubkey>,
    pub terms: TermsV1,
    pub collateral_vault: Pubkey,
    pub usdc_vault: Pubkey,
    pub vault_authority: Pubkey,
    pub receipt_mint: Option<Pubkey>,
    pub rent_payer: Pubkey,
    pub collateral_vault_rent_payer: Pubkey,
    pub usdc_vault_rent_payer: Option<Pubkey>,
    pub accepted_at: i64,
    pub funding_deadline: i64,
    pub funded_at: Option<i64>,
    pub drawn_at: Option<i64>,
    pub maturity: Option<i64>,
    pub draw_deadline: Option<i64>,
    pub state: LoanStateBytes,
    pub lender_entitlement: u64,
    pub lender_resolved: bool,
    pub surplus: u64,
    pub surplus_resolved: bool,
    pub fee_paid: u64,
    pub fee_resolved: bool,
    pub collateral_resolved: bool,
    pub principal_loss: u64,
    pub interest_loss: u64,
    pub sale_proceeds: u64,
    pub bump: u8,
    pub authority_bump: u8,
    pub collateral_vault_bump: u8,
    pub usdc_vault_bump: Option<u8>,
    pub receipt_mint_bump: Option<u8>,
}

pub struct LoanFixture {
    pub fx: Fixture,
    pub ids: Ids,
    pub borrower: Keypair,
    pub lender: Keypair,
    pub borrower_source: Pubkey,
    pub lender_source: Pubkey,
}

pub fn request_pda(market: Pubkey, request_id: u64) -> (Pubkey, u8) {
    Pubkey::find_program_address(
        &[REQUEST_SEED, market.as_ref(), &request_id.to_le_bytes()],
        &LENDING_ID,
    )
}

pub fn loan_pdas(request: Pubkey) -> (Pubkey, u8, Pubkey, u8, Pubkey, u8, Pubkey, u8, Pubkey, u8) {
    let (loan, bump) = Pubkey::find_program_address(&[LOAN_SEED, request.as_ref()], &LENDING_ID);
    let (authority, authority_bump) =
        Pubkey::find_program_address(&[VAULT_AUTHORITY_SEED, loan.as_ref()], &LENDING_ID);
    let (collateral_vault, collateral_vault_bump) =
        Pubkey::find_program_address(&[COLLATERAL_VAULT_SEED, loan.as_ref()], &LENDING_ID);
    let (usdc_vault, usdc_vault_bump) =
        Pubkey::find_program_address(&[USDC_VAULT_SEED, loan.as_ref()], &LENDING_ID);
    let (receipt_mint, receipt_mint_bump) =
        Pubkey::find_program_address(&[RECEIPT_SEED, loan.as_ref()], &LENDING_ID);
    (
        loan,
        bump,
        authority,
        authority_bump,
        collateral_vault,
        collateral_vault_bump,
        usdc_vault,
        usdc_vault_bump,
        receipt_mint,
        receipt_mint_bump,
    )
}

/// Market is bootstrapped; borrower holds 1B SPCX, lender holds 100M USDC.
pub fn setup() -> LoanFixture {
    let mut fx = boot();
    let ids = fx.ids();
    let admin = fx.bootstrap.insecure_clone();
    let borrower = Keypair::new();
    let lender = Keypair::new();
    fund(&mut fx.svm, &borrower);
    fund(&mut fx.svm, &lender);
    let init = send(
        &mut fx.svm,
        &admin,
        &[&admin],
        init_market_ix(ids, admin.pubkey(), InitLimits::default()),
    );
    assert!(init.is_ok(), "market setup failed: {init:?}");

    let borrower_source = create_token_account(
        &mut fx.svm,
        &admin,
        &ids.collateral_mint,
        &borrower.pubkey(),
        TOKEN_2022_PROGRAM,
    );
    let lender_source = create_token_account(
        &mut fx.svm,
        &admin,
        &ids.usdc_mint,
        &lender.pubkey(),
        CLASSIC_TOKEN_PROGRAM,
    );
    mint_to(
        &mut fx.svm,
        &admin,
        &ids.collateral_mint,
        &borrower_source,
        &admin,
        1_000_000_000_000,
        TOKEN_2022_PROGRAM,
    );
    mint_to(
        &mut fx.svm,
        &admin,
        &ids.usdc_mint,
        &lender_source,
        &admin,
        100_000_000_000,
        CLASSIC_TOKEN_PROGRAM,
    );
    LoanFixture {
        fx,
        ids,
        borrower,
        lender,
        borrower_source,
        lender_source,
    }
}

pub fn create_mint(
    svm: &mut LiteSVM,
    payer: &Keypair,
    token_program: Pubkey,
    decimals: u8,
) -> Pubkey {
    let authority = payer.pubkey();
    if token_program == TOKEN_2022_PROGRAM {
        let mint = Keypair::new();
        let lamports = svm.minimum_balance_for_rent_exemption(82);
        let ix1 = solana_system_interface::instruction::create_account(
            &payer.pubkey(),
            &mint.pubkey(),
            lamports,
            82,
            &token_program,
        );
        let ix2 = spl_token_2022_interface::instruction::initialize_mint(
            &token_program,
            &mint.pubkey(),
            &authority,
            None,
            decimals,
        )
        .expect("initialize_mint");
        send(svm, payer, &[payer, &mint], ix1).expect("create mint account");
        send(svm, payer, &[payer], ix2).expect("init 2022 mint");
        return mint.pubkey();
    }
    litesvm_token::CreateMint::new(svm, payer)
        .decimals(decimals)
        .authority(&authority)
        .token_program_id(&token_program)
        .send()
        .expect("create classic mint")
}

pub fn ata_address(wallet: &Pubkey, mint: &Pubkey, token_program: &Pubkey) -> Pubkey {
    anchor_spl::associated_token::get_associated_token_address_with_program_id(
        wallet,
        mint,
        token_program,
    )
}

pub fn create_token_account(
    svm: &mut LiteSVM,
    payer: &Keypair,
    mint: &Pubkey,
    owner: &Pubkey,
    token_program: Pubkey,
) -> Pubkey {
    if token_program == TOKEN_2022_PROGRAM {
        let account = Keypair::new();
        let lamports = svm.minimum_balance_for_rent_exemption(165);
        let ix1 = solana_system_interface::instruction::create_account(
            &payer.pubkey(),
            &account.pubkey(),
            lamports,
            165,
            &token_program,
        );
        let ix2 = spl_token_2022_interface::instruction::initialize_account(
            &token_program,
            &account.pubkey(),
            mint,
            owner,
        )
        .expect("initialize_account");
        send(svm, payer, &[payer, &account], ix1).expect("create token account");
        send(svm, payer, &[payer], ix2).expect("init 2022 account");
        return account.pubkey();
    }
    litesvm_token::CreateAccount::new(svm, payer, mint)
        .owner(owner)
        .token_program_id(&token_program)
        .send()
        .expect("create classic account")
}

pub fn mint_to(
    svm: &mut LiteSVM,
    payer: &Keypair,
    mint: &Pubkey,
    dest: &Pubkey,
    authority: &Keypair,
    amount: u64,
    token_program: Pubkey,
) {
    if token_program == TOKEN_2022_PROGRAM {
        let ix = spl_token_2022_interface::instruction::mint_to(
            &token_program,
            mint,
            dest,
            &authority.pubkey(),
            &[],
            amount,
        )
        .expect("mint_to");
        send(svm, payer, &[payer, authority], ix).expect("mint 2022");
        return;
    }
    litesvm_token::MintTo::new(svm, payer, mint, dest, amount)
        .send()
        .expect("mint classic");
}

pub fn token_balance(svm: &LiteSVM, account: &Pubkey) -> u64 {
    let data = &svm.get_account(account).expect("token account").data;
    u64::from_le_bytes(data[64..72].try_into().unwrap())
}

pub fn read_request(svm: &LiteSVM, address: Pubkey) -> Option<RequestBytes> {
    let account = svm.get_account(&address)?;
    let mut data = &account.data[8..];
    RequestBytes::deserialize(&mut data).ok()
}

pub fn read_loan(svm: &LiteSVM, address: Pubkey) -> Option<LoanBytes> {
    let account = svm.get_account(&address)?;
    let mut data = &account.data[8..];
    LoanBytes::deserialize(&mut data).ok()
}

pub fn create_request_ix(
    ids: Ids,
    borrower: Pubkey,
    expected_request_id: u64,
    collateral_amount: u64,
    principal: u64,
    term_rate_bps: u16,
    duration_seconds: u64,
) -> Instruction {
    let (request, _) = request_pda(ids.market, expected_request_id);
    let mut args = expected_request_id.to_le_bytes().to_vec();
    args.extend_from_slice(&collateral_amount.to_le_bytes());
    args.extend_from_slice(&principal.to_le_bytes());
    args.extend_from_slice(&term_rate_bps.to_le_bytes());
    args.extend_from_slice(&duration_seconds.to_le_bytes());
    instruction(
        "create_request",
        vec![
            AccountMeta::new(borrower, true),
            AccountMeta::new(ids.market, false),
            AccountMeta::new_readonly(ids.oracle, false),
            AccountMeta::new(request, false),
            AccountMeta::new_readonly(ids.collateral_mint, false),
            AccountMeta::new_readonly(ids.usdc_mint, false),
            AccountMeta::new_readonly(anchor_lang::system_program::ID, false),
        ],
        &args,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn accept_and_deposit_ix(
    ids: Ids,
    borrower: Pubkey,
    request: Pubkey,
    loan: Pubkey,
    collateral_vault: Pubkey,
    vault_authority: Pubkey,
    borrower_source: Pubkey,
    expected_terms: &TermsV1,
) -> Instruction {
    let mut args = borsh::to_vec(expected_terms).expect("serialize terms");
    let mut data_args = Vec::new();
    data_args.append(&mut args);
    instruction(
        "accept_and_deposit",
        vec![
            AccountMeta::new(borrower, true),
            AccountMeta::new_readonly(ids.market, false),
            AccountMeta::new_readonly(ids.oracle, false),
            AccountMeta::new(request, false),
            AccountMeta::new(loan, false),
            AccountMeta::new(collateral_vault, false),
            AccountMeta::new_readonly(vault_authority, false),
            AccountMeta::new(borrower_source, false),
            AccountMeta::new_readonly(ids.collateral_mint, false),
            AccountMeta::new_readonly(TOKEN_2022_PROGRAM, false),
            AccountMeta::new_readonly(anchor_lang::system_program::ID, false),
        ],
        &data_args,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn close_request_ix(
    market: Pubkey,
    borrower: Pubkey,
    request: Pubkey,
    loan: Option<Pubkey>,
    collateral_vault: Option<Pubkey>,
    vault_authority: Option<Pubkey>,
    borrower_collateral_ata: Option<Pubkey>,
    collateral_mint: Pubkey,
) -> Instruction {
    let mut accounts = vec![
        AccountMeta::new(borrower, true),
        AccountMeta::new_readonly(market, false),
        AccountMeta::new(request, false),
        AccountMeta::new_readonly(anchor_lang::system_program::ID, false),
        AccountMeta::new_readonly(anchor_spl::associated_token::ID, false),
    ];
    if let (Some(loan), Some(vault), Some(authority), Some(ata)) = (
        loan,
        collateral_vault,
        vault_authority,
        borrower_collateral_ata,
    ) {
        accounts.push(AccountMeta::new(loan, false));
        accounts.push(AccountMeta::new(vault, false));
        accounts.push(AccountMeta::new_readonly(authority, false));
        accounts.push(AccountMeta::new_readonly(collateral_mint, false));
        accounts.push(AccountMeta::new_readonly(TOKEN_2022_PROGRAM, false));
        accounts.push(AccountMeta::new(ata, false));
    }
    instruction("close_request", accounts, &[])
}

#[allow(clippy::too_many_arguments)]
pub fn fund_loan_ix(
    ids: Ids,
    lender: Pubkey,
    request: Pubkey,
    loan: Pubkey,
    collateral_vault: Pubkey,
    vault_authority: Pubkey,
    usdc_vault: Pubkey,
    lender_source: Pubkey,
    receipt_mint: Pubkey,
    lender_receipt_ata: Pubkey,
    expected_terms: &TermsV1,
) -> Instruction {
    let data_args = borsh::to_vec(expected_terms).expect("serialize terms");
    instruction(
        "fund_loan",
        vec![
            AccountMeta::new(lender, true),
            AccountMeta::new_readonly(ids.market, false),
            AccountMeta::new_readonly(ids.oracle, false),
            AccountMeta::new_readonly(request, false),
            AccountMeta::new(loan, false),
            AccountMeta::new_readonly(collateral_vault, false),
            AccountMeta::new_readonly(ids.collateral_mint, false),
            AccountMeta::new(usdc_vault, false),
            AccountMeta::new(lender_source, false),
            AccountMeta::new_readonly(ids.usdc_mint, false),
            AccountMeta::new_readonly(CLASSIC_TOKEN_PROGRAM, false),
            AccountMeta::new(receipt_mint, false),
            AccountMeta::new(lender_receipt_ata, false),
            AccountMeta::new_readonly(vault_authority, false),
            AccountMeta::new_readonly(anchor_lang::system_program::ID, false),
            AccountMeta::new_readonly(anchor_spl::associated_token::ID, false),
            AccountMeta::new_readonly(RENT_SYSVAR, false),
        ],
        &data_args,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn draw_down_ix(
    ids: Ids,
    borrower: Pubkey,
    loan: Pubkey,
    collateral_vault: Pubkey,
    usdc_vault: Pubkey,
    vault_authority: Pubkey,
    borrower_usdc_ata: Pubkey,
    expected_terms: &TermsV1,
) -> Instruction {
    let data_args = borsh::to_vec(expected_terms).expect("serialize terms");
    instruction(
        "draw_down",
        vec![
            AccountMeta::new(borrower, true),
            AccountMeta::new_readonly(ids.market, false),
            AccountMeta::new_readonly(ids.oracle, false),
            AccountMeta::new(loan, false),
            AccountMeta::new_readonly(collateral_vault, false),
            AccountMeta::new(usdc_vault, false),
            AccountMeta::new_readonly(ids.collateral_mint, false),
            AccountMeta::new_readonly(ids.usdc_mint, false),
            AccountMeta::new_readonly(TOKEN_2022_PROGRAM, false),
            AccountMeta::new_readonly(CLASSIC_TOKEN_PROGRAM, false),
            AccountMeta::new_readonly(vault_authority, false),
            AccountMeta::new(borrower_usdc_ata, false),
            AccountMeta::new_readonly(anchor_lang::system_program::ID, false),
            AccountMeta::new_readonly(anchor_spl::associated_token::ID, false),
        ],
        &data_args,
    )
}
