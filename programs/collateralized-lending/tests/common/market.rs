//! Raw LiteSVM fixtures and wire helpers for IX-01..03/06.
//! Keep the account mirror independent of program types so this test surface
//! can establish red-first behavior before the handlers are implemented.
#![allow(dead_code)]

pub use anchor_lang::prelude::Pubkey;
use anchor_lang::{AccountSerialize, AnchorDeserialize, AnchorSerialize};
use litesvm::LiteSVM;
use sha2::{Digest, Sha256};
use solana_account::Account;
use solana_clock::Clock;
use solana_instruction::{AccountMeta, Instruction};
use solana_keypair::{read_keypair_file, Keypair};
use solana_message::{Message, VersionedMessage};
use solana_signer::Signer;
use solana_transaction::versioned::VersionedTransaction;
use test_swap::TestVenue;
pub use test_swap::{CLASSIC_TOKEN_PROGRAM, TOKEN_2022_PROGRAM};

pub const LENDING_ID: Pubkey = collateralized_lending::ID;
pub const MARKET_ID: u64 = 41;
pub const VENUE_ID: u64 = 73;
pub const MARKET_SEED: &[u8] = b"market";
pub const ORACLE_SEED: &[u8] = b"oracle";
pub const BOOTSTRAP_LAMPORTS: u64 = 50_000_000_000;
pub const MIN_DURATION: u64 = 60;
pub const MAX_DURATION: u64 = 604_800;
pub const MIN_PRINCIPAL: u64 = 1_000_000;
pub const MAX_PRINCIPAL: u64 = 10_000_000_000;
pub const MAX_COLLATERAL: u64 = 1_000_000_000_000;
pub const MAX_TERM_RATE_BPS: u16 = 10_000;
pub const MAX_FEE_BPS: u16 = 1_000;
pub const MAX_PRICE: u64 = 1_000_000_000_000;
pub const MAX_PRICE_UNITS: u64 = MAX_PRICE;
pub const MAX_ORACLE_AGE: u64 = 300;
pub const MAX_CONFIDENCE_BPS: u16 = 100;
pub const LIQUIDATION_RATIO_BPS: u16 = 9_500;
pub const FUNDING_WINDOW: u64 = 604_800;
pub const DRAWDOWN_WINDOW: u64 = 86_400;
pub const DECIMALS: u8 = 6;
/// Spec allocation summary: 8-byte discriminator + 491 Borsh bytes.
pub const MARKET_ACCOUNT_BYTES: usize = 499;
/// Spec allocation summary: 8-byte discriminator + 123 Borsh bytes.
pub const ORACLE_ACCOUNT_BYTES: usize = 131;
pub const INITIAL_PRICE: u64 = 125_000_000;
pub const INITIAL_FEE_BPS: u16 = 50;
pub const INITIAL_LTV_BPS: u16 = 5_000;
pub const INITIAL_BUFFER_BPS: u16 = 1_000;

#[derive(AnchorDeserialize, AnchorSerialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct InitLimits {
    pub min_duration_seconds: u64,
    pub max_duration_seconds: u64,
    pub min_principal: u64,
    pub max_principal: u64,
    pub max_collateral: u64,
    pub max_term_rate_bps: u16,
    pub max_fee_bps: u16,
}

impl Default for InitLimits {
    fn default() -> Self {
        Self {
            min_duration_seconds: MIN_DURATION,
            max_duration_seconds: MAX_DURATION,
            min_principal: MIN_PRINCIPAL,
            max_principal: MAX_PRINCIPAL,
            max_collateral: MAX_COLLATERAL,
            max_term_rate_bps: MAX_TERM_RATE_BPS,
            max_fee_bps: MAX_FEE_BPS,
        }
    }
}

#[derive(AnchorDeserialize, AnchorSerialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct MarketBytes {
    pub schema_version: u8,
    pub market_id: u64,
    pub admin: Pubkey,
    pub mock_issuer: Pubkey,
    pub oracle_publisher: Pubkey,
    pub treasury_wallet: Pubkey,
    pub collateral_mint: Pubkey,
    pub usdc_mint: Pubkey,
    pub collateral_token_program: Pubkey,
    pub usdc_token_program: Pubkey,
    pub oracle: Pubkey,
    pub swap_program: Pubkey,
    pub venue: Pubkey,
    pub rent_payer: Pubkey,
    pub collateral_decimals: u8,
    pub usdc_decimals: u8,
    pub limits: InitLimits,
    pub request_seq: u64,
    pub max_ltv_bps: u16,
    pub volatility_buffer_bps: u16,
    pub fee_bps: u16,
    pub paused: bool,
    pub oracle_max_age_seconds: u64,
    pub max_confidence_bps: u16,
    pub max_price_units: u64,
    pub min_proceeds_bps: u16,
    pub funding_window_seconds: u64,
    pub drawdown_window_seconds: u64,
    pub bump: u8,
}

#[derive(AnchorDeserialize, AnchorSerialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct OracleBytes {
    pub schema_version: u8,
    pub market: Pubkey,
    pub publisher: Pubkey,
    pub rent_payer: Pubkey,
    pub price_units: u64,
    pub confidence_units: u64,
    pub published_at: i64,
    pub has_observation: bool,
    pub bump: u8,
}

pub struct Fixture {
    pub svm: LiteSVM,
    pub bootstrap: Keypair,
    pub collateral_mint: Pubkey,
    pub usdc_mint: Pubkey,
    pub market: Pubkey,
    pub oracle: Pubkey,
    pub venue: Pubkey,
    pub venue_authority: Pubkey,
    pub collateral_reserve: Pubkey,
    pub usdc_reserve: Pubkey,
}

pub fn boot() -> Fixture {
    let mut svm = LiteSVM::new();
    let bootstrap_path = std::env::var("BOOTSTRAP_KEYPAIR_PATH")
        .expect("BOOTSTRAP_KEYPAIR_PATH must point to an ephemeral test keypair");
    let bootstrap = read_keypair_file(bootstrap_path).expect("read ephemeral bootstrap keypair");
    let configured_bootstrap = std::env::var("BOOTSTRAP_AUTHORITY")
        .expect("BOOTSTRAP_AUTHORITY must be set for the SBF build");
    assert_eq!(bootstrap.pubkey().to_string(), configured_bootstrap);
    svm.airdrop(&bootstrap.pubkey(), BOOTSTRAP_LAMPORTS)
        .expect("airdrop bootstrap");

    svm.add_program(LENDING_ID, &artifact("collateralized_lending"))
        .unwrap_or_else(|error| panic!("load collateralized_lending.so: {error:?}"));
    svm.add_program(test_swap::ID, &artifact("test_swap"))
        .unwrap_or_else(|error| panic!("load test_swap.so: {error:?}"));

    let operator = bootstrap.pubkey();
    let collateral_mint = Pubkey::new_unique();
    let usdc_mint = Pubkey::new_unique();
    set_mint(&mut svm, collateral_mint, TOKEN_2022_PROGRAM, operator, 6);
    set_mint(&mut svm, usdc_mint, CLASSIC_TOKEN_PROGRAM, operator, 6);

    let venue_id_bytes = VENUE_ID.to_le_bytes();
    let (venue, venue_bump) =
        Pubkey::find_program_address(&[b"venue", venue_id_bytes.as_ref()], &test_swap::ID);
    let (venue_authority, authority_bump) =
        Pubkey::find_program_address(&[b"venue_authority", venue.as_ref()], &test_swap::ID);
    let (collateral_reserve, collateral_reserve_bump) =
        Pubkey::find_program_address(&[b"collateral_reserve", venue.as_ref()], &test_swap::ID);
    let (usdc_reserve, usdc_reserve_bump) =
        Pubkey::find_program_address(&[b"usdc_reserve", venue.as_ref()], &test_swap::ID);
    let venue_state = TestVenue {
        schema_version: 1,
        venue_id: VENUE_ID,
        operator,
        collateral_mint,
        usdc_mint,
        collateral_token_program: TOKEN_2022_PROGRAM,
        usdc_token_program: CLASSIC_TOKEN_PROGRAM,
        authority: venue_authority,
        collateral_reserve,
        usdc_reserve,
        rent_payer: operator,
        price_units: INITIAL_PRICE,
        bump: venue_bump,
        authority_bump,
        collateral_reserve_bump,
        usdc_reserve_bump,
    };
    let mut venue_data = Vec::new();
    venue_state
        .try_serialize(&mut venue_data)
        .expect("serialize TestVenue fixture");
    set_account(&mut svm, venue, test_swap::ID, venue_data);
    set_token_account(
        &mut svm,
        collateral_reserve,
        TOKEN_2022_PROGRAM,
        collateral_mint,
        venue_authority,
    );
    set_token_account(
        &mut svm,
        usdc_reserve,
        CLASSIC_TOKEN_PROGRAM,
        usdc_mint,
        venue_authority,
    );

    let market_id_bytes = MARKET_ID.to_le_bytes();
    let (market, _) =
        Pubkey::find_program_address(&[MARKET_SEED, market_id_bytes.as_ref()], &LENDING_ID);
    let (oracle, _) = Pubkey::find_program_address(&[ORACLE_SEED, market.as_ref()], &LENDING_ID);
    Fixture {
        svm,
        bootstrap,
        collateral_mint,
        usdc_mint,
        market,
        oracle,
        venue,
        venue_authority,
        collateral_reserve,
        usdc_reserve,
    }
}

fn set_mint(svm: &mut LiteSVM, key: Pubkey, owner: Pubkey, authority: Pubkey, decimals: u8) {
    // Fixture mints use the base layout both token programs accept; the
    // profile checks under test reject anything beyond it.
    let mut data = vec![0; 82];
    data[..4].copy_from_slice(&1u32.to_le_bytes());
    data[4..36].copy_from_slice(authority.as_ref());
    data[44] = decimals;
    data[45] = 1;
    set_account(svm, key, owner, data);
}

fn set_token_account(
    svm: &mut LiteSVM,
    key: Pubkey,
    token_program: Pubkey,
    mint: Pubkey,
    authority: Pubkey,
) {
    let mut data = vec![0; 165];
    data[..32].copy_from_slice(mint.as_ref());
    data[32..64].copy_from_slice(authority.as_ref());
    data[108] = 1;
    set_account(svm, key, token_program, data);
}

fn set_account(svm: &mut LiteSVM, key: Pubkey, owner: Pubkey, data: Vec<u8>) {
    let lamports = svm.minimum_balance_for_rent_exemption(data.len());
    svm.set_account(
        key,
        Account {
            lamports,
            data,
            owner,
            executable: false,
            rent_epoch: 0,
        },
    )
    .expect("inject fixture account");
}

#[derive(Clone, Copy, Debug)]
pub struct Ids {
    pub market: Pubkey,
    pub oracle: Pubkey,
    pub collateral_mint: Pubkey,
    pub usdc_mint: Pubkey,
    pub venue: Pubkey,
    pub venue_authority: Pubkey,
    pub collateral_reserve: Pubkey,
    pub usdc_reserve: Pubkey,
}

impl Fixture {
    /// Copyable account addresses so instruction builders never hold a borrow
    /// on the fixture while `send` mutably borrows the SVM.
    pub fn ids(&self) -> Ids {
        Ids {
            market: self.market,
            oracle: self.oracle,
            collateral_mint: self.collateral_mint,
            usdc_mint: self.usdc_mint,
            venue: self.venue,
            venue_authority: self.venue_authority,
            collateral_reserve: self.collateral_reserve,
            usdc_reserve: self.usdc_reserve,
        }
    }
}

pub fn init_market_ix(ids: Ids, bootstrap: Pubkey, limits: InitLimits) -> Instruction {
    let mut args = Vec::with_capacity(8 + 5 * 8 + 2 * 2);
    args.extend_from_slice(&MARKET_ID.to_le_bytes());
    args.extend_from_slice(&limits.min_duration_seconds.to_le_bytes());
    args.extend_from_slice(&limits.max_duration_seconds.to_le_bytes());
    args.extend_from_slice(&limits.min_principal.to_le_bytes());
    args.extend_from_slice(&limits.max_principal.to_le_bytes());
    args.extend_from_slice(&limits.max_collateral.to_le_bytes());
    args.extend_from_slice(&limits.max_term_rate_bps.to_le_bytes());
    args.extend_from_slice(&limits.max_fee_bps.to_le_bytes());
    instruction(
        "init_market",
        vec![
            AccountMeta::new(bootstrap, true),
            AccountMeta::new(ids.market, false),
            AccountMeta::new(ids.oracle, false),
            AccountMeta::new_readonly(ids.collateral_mint, false),
            AccountMeta::new_readonly(ids.usdc_mint, false),
            AccountMeta::new_readonly(TOKEN_2022_PROGRAM, false),
            AccountMeta::new_readonly(CLASSIC_TOKEN_PROGRAM, false),
            AccountMeta::new_readonly(bootstrap, false),
            AccountMeta::new_readonly(bootstrap, false),
            AccountMeta::new_readonly(bootstrap, false),
            AccountMeta::new_readonly(test_swap::ID, false),
            AccountMeta::new_readonly(ids.venue, false),
            AccountMeta::new_readonly(ids.venue_authority, false),
            AccountMeta::new_readonly(ids.collateral_reserve, false),
            AccountMeta::new_readonly(ids.usdc_reserve, false),
            AccountMeta::new_readonly(anchor_lang::system_program::ID, false),
        ],
        &args,
    )
}

pub fn set_market_params_ix(
    market: Pubkey,
    admin: Pubkey,
    fee_bps: u16,
    max_ltv_bps: u16,
    buffer_bps: u16,
    paused: bool,
) -> Instruction {
    let mut args = Vec::new();
    args.extend_from_slice(&fee_bps.to_le_bytes());
    args.extend_from_slice(&max_ltv_bps.to_le_bytes());
    args.extend_from_slice(&buffer_bps.to_le_bytes());
    args.push(u8::from(paused));
    instruction(
        "set_market_params",
        vec![
            AccountMeta::new_readonly(admin, true),
            AccountMeta::new(market, false),
        ],
        &args,
    )
}

pub fn set_paused_ix(market: Pubkey, admin: Pubkey, paused: bool) -> Instruction {
    instruction(
        "set_paused",
        vec![
            AccountMeta::new_readonly(admin, true),
            AccountMeta::new(market, false),
        ],
        &[u8::from(paused)],
    )
}

pub fn refresh_oracle_ix(
    market: Pubkey,
    oracle: Pubkey,
    publisher: Pubkey,
    price_units: u64,
    confidence_units: u64,
) -> Instruction {
    let mut args = price_units.to_le_bytes().to_vec();
    args.extend_from_slice(&confidence_units.to_le_bytes());
    instruction(
        "refresh_oracle",
        vec![
            AccountMeta::new_readonly(publisher, true),
            AccountMeta::new_readonly(market, false),
            AccountMeta::new(oracle, false),
        ],
        &args,
    )
}

pub fn instruction(name: &str, accounts: Vec<AccountMeta>, args: &[u8]) -> Instruction {
    let hash = Sha256::digest(format!("global:{name}").as_bytes());
    let mut data = hash[..8].to_vec();
    data.extend_from_slice(args);
    Instruction {
        program_id: LENDING_ID,
        accounts,
        data,
    }
}

pub fn send(
    svm: &mut LiteSVM,
    fee_payer: &Keypair,
    signers: &[&Keypair],
    ix: Instruction,
) -> Result<(), String> {
    svm.expire_blockhash();
    let mut seen = std::collections::HashSet::new();
    let unique: Vec<&Keypair> = signers
        .iter()
        .filter(|signer| seen.insert(signer.pubkey()))
        .copied()
        .collect();
    let message =
        Message::new_with_blockhash(&[ix], Some(&fee_payer.pubkey()), &svm.latest_blockhash());
    let transaction = VersionedTransaction::try_new(VersionedMessage::Legacy(message), &unique)
        .expect("sign test transaction");
    let result = svm.send_transaction(transaction);
    svm.expire_blockhash();
    result.map(|_| ()).map_err(|error| format!("{error:?}"))
}

pub fn read_market(svm: &LiteSVM, address: Pubkey) -> Option<MarketBytes> {
    let account = svm.get_account(&address)?;
    let mut data = &account.data[8..];
    MarketBytes::deserialize(&mut data).ok()
}

pub fn read_oracle(svm: &LiteSVM, address: Pubkey) -> Option<OracleBytes> {
    let account = svm.get_account(&address)?;
    let mut data = &account.data[8..];
    OracleBytes::deserialize(&mut data).ok()
}

pub fn account_data(svm: &LiteSVM, address: Pubkey) -> Vec<u8> {
    svm.get_account(&address).expect("expected account").data
}

pub fn fund(svm: &mut LiteSVM, recipient: &Keypair) {
    svm.airdrop(&recipient.pubkey(), BOOTSTRAP_LAMPORTS)
        .expect("airdrop test actor");
}

pub fn read_clock(svm: &LiteSVM) -> Clock {
    svm.get_sysvar()
}

pub fn set_clock(svm: &mut LiteSVM, clock: &Clock) {
    svm.set_sysvar(clock);
}

pub fn artifact(program: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/deploy/{program}.so"));
    std::fs::read(&path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}
