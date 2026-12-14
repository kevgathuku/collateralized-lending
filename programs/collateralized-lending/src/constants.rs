use anchor_lang::prelude::*;

/// PDA seed for the versioned market record: `[b"market", market_id_le]`.
#[constant]
pub const MARKET_SEED: &[u8] = b"market";
/// PDA seed for the market-owned price observation: `[b"oracle", market]`.
#[constant]
pub const ORACLE_SEED: &[u8] = b"oracle";
/// PDA seed for the loan request record: `[b"request", market, request_id_le]`.
#[constant]
pub const REQUEST_SEED: &[u8] = b"request";
/// PDA seed for the loan record: `[b"loan", request]`.
#[constant]
pub const LOAN_SEED: &[u8] = b"loan";
/// PDA seed for the loan signing authority (address only, no account data).
#[constant]
pub const VAULT_AUTHORITY_SEED: &[u8] = b"vault_authority";
/// PDA seed for the Token-2022 collateral vault.
#[constant]
pub const COLLATERAL_VAULT_SEED: &[u8] = b"collateral_vault";
/// PDA seed for the classic SPL USDC vault.
#[constant]
pub const USDC_VAULT_SEED: &[u8] = b"usdc_vault";
/// PDA seed for the zero-decimal receipt mint.
#[constant]
pub const RECEIPT_SEED: &[u8] = b"receipt";

/// Collateral vault allocation: the spec allocation summary pins 170 bytes
/// for base account plus ImmutableOwner TLV, and the deployed Token-2022
/// program rejects `initialize_immutable_owner` below that size.
pub const COLLATERAL_VAULT_SPACE: usize = 170;
/// Classic SPL USDC vault allocation.
pub const USDC_VAULT_SPACE: usize = 165;
/// Classic SPL receipt mint allocation.
pub const RECEIPT_MINT_SPACE: usize = 82;

/// On-chain schema versions; bump on any layout change.
#[constant]
pub const MARKET_SCHEMA_VERSION: u8 = 1;
#[constant]
pub const ORACLE_SCHEMA_VERSION: u8 = 1;

/// Fixed devnet profile bounds live in [`crate::financial`] next to the
/// math they constrain; this file holds only Anchor/wire-level constants.
/// Initial mutable configuration applied at bootstrap.
#[constant]
pub const INITIAL_FEE_BPS: u16 = 50;
#[constant]
pub const INITIAL_MAX_LTV_BPS: u16 = 5_000;
#[constant]
pub const INITIAL_VOLATILITY_BUFFER_BPS: u16 = 1_000;

/// Fixed lifecycle windows in seconds.
#[constant]
pub const FUNDING_WINDOW_SECONDS: u64 = 604_800;
#[constant]
pub const DRAWDOWN_WINDOW_SECONDS: u64 = 86_400;

/// Oracle health bounds: prices are quote units per whole collateral token.
/// Plain const: the value exceeds what `#[constant]` can represent.
pub const MAX_PRICE_UNITS: u64 = 1_000_000_000_000;
#[constant]
pub const INITIAL_PRICE_UNITS: u64 = 125_000_000;
#[constant]
pub const MAX_ORACLE_AGE_SECONDS: u64 = 300;
#[constant]
pub const MAX_CONFIDENCE_BPS: u16 = 100;
/// Minimum liquidation ratio, basis points of unbuffered oracle value.
#[constant]
pub const LIQUIDATION_RATIO_BPS: u16 = 9_500;

/// Both mock assets use six decimals.
#[constant]
pub const MINT_DECIMALS: u8 = 6;

/// Canonical classic SPL Token program (Mock USDC, receipts).
pub const CLASSIC_TOKEN_PROGRAM: Pubkey = pubkey!("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");
/// Canonical Token-2022 program (Mock SPCX collateral).
pub const TOKEN_2022_PROGRAM: Pubkey = pubkey!("TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb");

/// Deployment-authorized bootstrap identity, baked in at SBF build time from
/// the `BOOTSTRAP_AUTHORITY` deployment-profile variable (see build.rs).
/// Never supplied as an instruction argument.
pub const BOOTSTRAP_AUTHORITY: Pubkey = Pubkey::from_str_const(env!("BOOTSTRAP_AUTHORITY"));
