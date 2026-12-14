use anchor_lang::prelude::*;
use anchor_spl::token_interface::Mint;

use crate::{constants::*, financial::TermsV1};

/// Versioned market record. Field order and sizes follow the spec
/// allocation summary: 491 Borsh bytes, 499 with discriminator. Immutable
/// identities pin the deployment profile; only fee, LTV, buffer and pause
/// change after bootstrap. PDA seeds: `[b"market", market_id_le]` under
/// the lending program.
#[account]
#[derive(InitSpace)]
pub struct Market {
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
    /// TestOracle PDA owned by this market.
    pub oracle: Pubkey,
    pub swap_program: Pubkey,
    pub venue: Pubkey,
    pub rent_payer: Pubkey,
    pub collateral_decimals: u8,
    pub usdc_decimals: u8,
    pub limits: InitLimitsV1,
    /// Monotonic request counter; IDs start at 0 and are never reused.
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

/// Lending-program-owned price observation: 123 Borsh bytes, 131 with
/// discriminator. PDA seeds: `[b"oracle", market]` under the lending
/// program. The publisher never supplies the timestamp; the program assigns
/// chain time on update.
#[account]
#[derive(InitSpace)]
pub struct TestOracle {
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

/// Request lifecycle states, in spec order.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub enum RequestStatus {
    Open,
    Accepted,
    Cancelled,
}

/// Loan lifecycle states, in spec order.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub enum LoanState {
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

/// Immutable borrow request. PDA seeds: `[b"request", market, request_id_le]`
/// under the lending program. 166 Borsh bytes, 174 with discriminator.
#[account]
#[derive(InitSpace)]
pub struct LoanRequest {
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
    pub status: RequestStatus,
    pub bump: u8,
}

/// Loan record bound to one accepted request. PDA seeds: `[b"loan", request]`
/// under the lending program. 521 Borsh bytes, 529 with discriminator.
/// Optional accounts/timestamps are set exactly when their lifecycle event
/// occurs; handlers never accept them from callers.
#[account]
#[derive(InitSpace)]
pub struct Loan {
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
    pub state: LoanState,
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

/// Validated adaptation of the pure lifecycle domain to stored accounts.
/// Builds the domain value from recorded fields so handlers reuse the
/// tested transition table instead of reimplementing state gates.
///
/// REQ-27: fresh healthy observation for the market at chain time `now`.
/// Stale, missing, out-of-range or overconfident feeds fail; a failed check
/// never touches state.
pub fn current_price(
    market_key: &Pubkey,
    market: &Market,
    oracle: &TestOracle,
    now: i64,
) -> Result<u64> {
    use crate::error::ErrorCode;
    require_keys_eq!(oracle.market, *market_key, ErrorCode::OracleUnavailable);
    require!(oracle.has_observation, ErrorCode::OracleUnavailable);
    require!(
        oracle.price_units > 0 && oracle.price_units <= market.max_price_units,
        ErrorCode::OracleInvalid
    );
    require!(
        (oracle.confidence_units as u128)
            .checked_mul(10_000)
            .and_then(|left| {
                (oracle.price_units as u128)
                    .checked_mul(market.max_confidence_bps as u128)
                    .map(|right| left <= right)
            })
            .unwrap_or(false),
        ErrorCode::OracleInvalid
    );
    let age = now
        .checked_sub(oracle.published_at)
        .ok_or(error!(ErrorCode::ArithmeticError))?;
    require!(
        age >= 0 && (age as u64) <= market.oracle_max_age_seconds,
        ErrorCode::OracleStale
    );
    Ok(oracle.price_units)
}

/// Map the pure domain transition error onto program errors.
pub fn map_lifecycle_error(error: crate::lifecycle::LifecycleError) -> anchor_lang::error::Error {
    use crate::{error::ErrorCode as E, lifecycle::LifecycleError as L};
    match error {
        L::InvalidState => E::InvalidState,
        L::InvalidDuration => E::InvalidDuration,
        L::ArithmeticOverflow => E::ArithmeticError,
        L::FundingExpired => E::RequestExpired,
        L::DrawdownExpired => E::DrawdownExpired,
        L::DrawdownWindowOpen => E::DrawdownWindowOpen,
        L::RepaymentExpired => E::RepaymentExpired,
        L::LoanNotMatured => E::LoanNotMatured,
    }
    .into()
}

macro_rules! impl_state_map {
    ($onchain:ty, $domain:ty, [$($variant:ident),*]) => {
        impl From<$onchain> for $domain {
            fn from(state: $onchain) -> Self {
                match state {
                    $(<$onchain>::$variant => Self::$variant,)*
                }
            }
        }
        impl From<$domain> for $onchain {
            fn from(state: $domain) -> Self {
                match state {
                    $(<$domain>::$variant => Self::$variant,)*
                }
            }
        }
    };
}

impl_state_map!(
    RequestStatus,
    crate::lifecycle::RequestState,
    [Open, Accepted, Cancelled]
);
impl_state_map!(
    LoanState,
    crate::lifecycle::LoanState,
    [Accepted, Funded, Active, Repaid, Defaulted, Liquidated, Cancelled, Refunded, Settled]
);

/// Bounds supplied to IX-01. May tighten the fixed devnet profile but never
/// exceed it; minima cannot go below the listed floors.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub struct InitLimitsV1 {
    pub min_duration_seconds: u64,
    pub max_duration_seconds: u64,
    pub min_principal: u64,
    pub max_principal: u64,
    pub max_collateral: u64,
    pub max_term_rate_bps: u16,
    pub max_fee_bps: u16,
}

impl InitLimitsV1 {
    /// REQ-28: ordered representable limits within the fixed profile.
    /// Delegates to the tested pure validator in [`crate::financial`].
    pub fn validate(&self) -> Result<()> {
        crate::financial::validate_init_limits(
            self.min_duration_seconds,
            self.max_duration_seconds,
            self.min_principal,
            self.max_principal,
            self.max_collateral,
            self.max_term_rate_bps,
            self.max_fee_bps,
        )
    }
}

/// REQ-46/REQ-28 mock-mint profile shared by market bootstrap and later
/// new-exposure checks: canonical program, six decimals, operator mint
/// authority, no freeze authority, no optional mint extensions.
pub fn validate_mock_mint(
    mint: &InterfaceAccount<Mint>,
    expected_program: Pubkey,
    expected_authority: Pubkey,
) -> Result<()> {
    use crate::error::ErrorCode;
    require_keys_eq!(
        *mint.to_account_info().owner,
        expected_program,
        ErrorCode::InvalidTokenProgram
    );
    require!(mint.decimals == MINT_DECIMALS, ErrorCode::InvalidMint);
    require!(
        mint.to_account_info().data_len() == 82,
        ErrorCode::InvalidMint
    );
    require!(
        Option::<Pubkey>::from(mint.mint_authority) == Some(expected_authority),
        ErrorCode::InvalidMint
    );
    require!(
        Option::<Pubkey>::from(mint.freeze_authority).is_none(),
        ErrorCode::InvalidMint
    );
    Ok(())
}
