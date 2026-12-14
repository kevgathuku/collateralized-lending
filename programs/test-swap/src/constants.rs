use anchor_lang::prelude::*;

/// PDA seeds (spec: Account identities table).
#[constant]
pub const VENUE_SEED: &[u8] = b"venue";
#[constant]
pub const VENUE_AUTHORITY_SEED: &[u8] = b"venue_authority";
#[constant]
pub const COLLATERAL_RESERVE_SEED: &[u8] = b"collateral_reserve";
#[constant]
pub const USDC_RESERVE_SEED: &[u8] = b"usdc_reserve";

/// Venue starts at 125 Mock USDC per whole Mock SPCX, in quote units.
/// Plain const: the value exceeds what `#[constant]` can represent.
pub const INITIAL_PRICE_UNITS: u64 = 125_000_000;
/// Operator price updates are accepted within 0..=MAX_PRICE_UNITS.
/// Plain const: the value exceeds what `#[constant]` can represent.
pub const MAX_PRICE_UNITS: u64 = 1_000_000_000_000;
/// Both mock assets use six decimals.
#[constant]
pub const MINT_DECIMALS: u8 = 6;

/// Scale divisor for six-decimal quote valuation:
/// `floor(units * price / 1_000_000)`. Plain const: kept out of the IDL.
pub const QUOTE_SCALE: u128 = 1_000_000;

/// Canonical classic SPL Token program (Mock USDC).
pub const CLASSIC_TOKEN_PROGRAM: Pubkey = pubkey!("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");
/// Canonical Token-2022 program (Mock SPCX).
pub const TOKEN_2022_PROGRAM: Pubkey = pubkey!("TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb");

/// Base Mint length: a mint with optional extensions is longer.
/// Plain const (`usize` has no IDL representation).
pub const BASE_MINT_LEN: usize = 82;
/// Base Token-2022 Account length: no extensions.
pub const BASE_TOKEN_ACCOUNT_LEN: usize = 165;
/// Token-2022 AccountType::Account, immediately before the TLV entries.
pub const ACCOUNT_TYPE_ACCOUNT: u8 = 2;
/// `ExtensionType::ImmutableOwner` discriminant: the only permitted account
/// extension. It carries no data (4-byte TLV header only).
pub const IMMUTABLE_OWNER_TYPE: u16 = 7;
/// Token-2022 TLV entry header: `type:u16 LE` + `len:u16 LE`.
pub const TLV_HEADER_LEN: usize = 4;
