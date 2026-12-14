//! Pure deterministic financial math for the devnet lending program.
//!
//! Implements the spec's "Configuration and exact financial rules"
//! (REQ-13/14/18/50/51/52, contracts V-02/V-03). All quantities are token
//! base units; every product/sum uses checked `u128` intermediates with floor
//! integer division at each stated stage and checked `u64` conversion. No
//! floats. No account serialization, instruction handlers, or token CPIs.

use anchor_lang::prelude::*;

use crate::error::ErrorCode;

/// Scale divisor for six-decimal quote valuation: `floor(Q * X / 1_000_000)`.
pub const QUOTE_SCALE: u128 = 1_000_000;
/// Basis-point denominator for buffer, LTV, rates, and fees.
pub const BPS_DENOM: u128 = 10_000;

/// Terms schema version. Reject unknown versions.
pub const TERMS_VERSION: u8 = 1;

// Devnet profile bounds (spec "Configuration and exact financial rules").
pub const MIN_DURATION_SECONDS: u64 = 60;
pub const MAX_DURATION_SECONDS: u64 = 604_800;
pub const MIN_PRINCIPAL: u64 = 1_000_000;
pub const MAX_PRINCIPAL: u64 = 10_000_000_000;
pub const MAX_COLLATERAL: u64 = 1_000_000_000_000;
pub const MAX_TERM_RATE_BPS: u16 = 10_000;
pub const MAX_FEE_BPS: u16 = 1_000;
pub const MAX_BPS: u16 = 10_000;

/// Canonical ordered TermsV1 value: the exact comparison contract for
/// acceptance and funding. Field order is part of the contract.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub struct TermsV1 {
    pub version: u8,
    pub collateral_amount: u64,
    pub principal: u64,
    pub term_rate_bps: u16,
    pub interest: u64,
    pub fee_bps: u16,
    pub fee: u64,
    pub duration_seconds: u64,
    pub repayment_total: u64,
}

/// `raw_value = floor(Q * X / 1_000_000)` with checked staging.
pub fn raw_value(collateral: u64, price_units: u64) -> Result<u64> {
    u64::try_from(
        (collateral as u128)
            .checked_mul(price_units as u128)
            .and_then(|v| v.checked_div(QUOTE_SCALE))
            .ok_or(error!(ErrorCode::ArithmeticError))?,
    )
    .map_err(|_| error!(ErrorCode::ArithmeticError))
}

/// `buffered_value = floor(raw * (10_000 - B) / 10_000)` with checked staging.
pub fn buffered_value(raw: u64, buffer_bps: u16) -> Result<u64> {
    require!(buffer_bps <= MAX_BPS, ErrorCode::InvalidAmount);
    u64::try_from(
        (raw as u128)
            .checked_mul((MAX_BPS - buffer_bps) as u128)
            .and_then(|v| v.checked_div(BPS_DENOM))
            .ok_or(error!(ErrorCode::ArithmeticError))?,
    )
    .map_err(|_| error!(ErrorCode::ArithmeticError))
}

/// `ltv_limit = floor(buffered * L / 10_000)` with checked staging.
pub fn ltv_limit(buffered: u64, ltv_bps: u16) -> Result<u64> {
    require!(ltv_bps <= MAX_BPS, ErrorCode::InvalidAmount);
    u64::try_from(
        (buffered as u128)
            .checked_mul(ltv_bps as u128)
            .and_then(|v| v.checked_div(BPS_DENOM))
            .ok_or(error!(ErrorCode::ArithmeticError))?,
    )
    .map_err(|_| error!(ErrorCode::ArithmeticError))
}

/// `eligible_limit = min(ltv_limit, market.max_principal)`. Pure cap, no error.
pub fn eligible_limit(ltv_limit: u64, max_principal: u64) -> u64 {
    ltv_limit.min(max_principal)
}

/// `interest = floor(P * R / 10_000)` with checked staging.
pub fn whole_term_interest(principal: u64, term_rate_bps: u16) -> Result<u64> {
    u64::try_from(
        (principal as u128)
            .checked_mul(term_rate_bps as u128)
            .and_then(|v| v.checked_div(BPS_DENOM))
            .ok_or(error!(ErrorCode::ArithmeticError))?,
    )
    .map_err(|_| error!(ErrorCode::ArithmeticError))
}

/// `fee = floor(P * F / 10_000)` with checked staging.
pub fn protocol_fee(principal: u64, fee_bps: u16) -> Result<u64> {
    u64::try_from(
        (principal as u128)
            .checked_mul(fee_bps as u128)
            .and_then(|v| v.checked_div(BPS_DENOM))
            .ok_or(error!(ErrorCode::ArithmeticError))?,
    )
    .map_err(|_| error!(ErrorCode::ArithmeticError))
}

/// `repayment = P + interest + fee` with checked addition.
pub fn repayment_total(principal: u64, interest: u64, fee: u64) -> Result<u64> {
    (principal as u128)
        .checked_add(interest as u128)
        .and_then(|v| v.checked_add(fee as u128))
        .and_then(|v| u64::try_from(v).ok())
        .ok_or(error!(ErrorCode::ArithmeticError))
}

/// Validate configurable init-time limits against the devnet profile.
/// Tighter limits pass; any loosened bound, unordered range, or empty range
/// fails without side effects.
#[allow(clippy::too_many_arguments)]
pub fn validate_init_limits(
    min_duration_seconds: u64,
    max_duration_seconds: u64,
    min_principal: u64,
    max_principal: u64,
    max_collateral: u64,
    max_term_rate_bps: u16,
    max_fee_bps: u16,
) -> Result<()> {
    require!(
        min_duration_seconds >= MIN_DURATION_SECONDS
            && max_duration_seconds <= MAX_DURATION_SECONDS
            && min_duration_seconds <= max_duration_seconds,
        ErrorCode::InvalidConfiguration
    );
    require!(
        min_principal >= MIN_PRINCIPAL
            && max_principal <= MAX_PRINCIPAL
            && min_principal <= max_principal,
        ErrorCode::InvalidConfiguration
    );
    require!(
        max_collateral > 0 && max_collateral <= MAX_COLLATERAL,
        ErrorCode::InvalidConfiguration
    );
    require!(
        max_term_rate_bps <= MAX_TERM_RATE_BPS,
        ErrorCode::InvalidConfiguration
    );
    require!(max_fee_bps <= MAX_FEE_BPS, ErrorCode::InvalidConfiguration);
    Ok(())
}

/// Market-configured bounds applied at quote time. Initialized within the
/// devnet profile by [`validate_init_limits`]; tighter test markets narrow
/// these ranges without loosening the profile.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, InitSpace, Debug)]
pub struct QuoteBounds {
    pub min_principal: u64,
    pub max_principal: u64,
    pub min_duration_seconds: u64,
    pub max_duration_seconds: u64,
    pub max_term_rate_bps: u16,
}

/// Recompute exact TermsV1 from the immutable request and current price and
/// configuration, enforcing every bound in order. Never resizes: an
/// over-limit principal fails with `LtvExceeded`.
#[allow(clippy::too_many_arguments)]
pub fn quote_terms(
    bounds: &QuoteBounds,
    collateral: u64,
    principal: u64,
    price_units: u64,
    buffer_bps: u16,
    ltv_bps: u16,
    term_rate_bps: u16,
    fee_bps: u16,
    duration_seconds: u64,
) -> Result<TermsV1> {
    require!(
        bounds.min_principal >= MIN_PRINCIPAL
            && bounds.max_principal <= MAX_PRINCIPAL
            && bounds.min_principal <= bounds.max_principal
            && bounds.min_duration_seconds >= MIN_DURATION_SECONDS
            && bounds.max_duration_seconds <= MAX_DURATION_SECONDS
            && bounds.min_duration_seconds <= bounds.max_duration_seconds
            && bounds.max_term_rate_bps <= MAX_TERM_RATE_BPS,
        ErrorCode::InvalidConfiguration
    );
    require!(
        collateral > 0 && collateral <= MAX_COLLATERAL,
        ErrorCode::InvalidAmount
    );
    require!(
        principal >= bounds.min_principal && principal <= MAX_PRINCIPAL,
        ErrorCode::InvalidAmount
    );
    require!(price_units > 0, ErrorCode::InvalidAmount);
    require!(fee_bps <= MAX_FEE_BPS, ErrorCode::InvalidAmount);
    require!(
        duration_seconds >= bounds.min_duration_seconds
            && duration_seconds <= bounds.max_duration_seconds,
        ErrorCode::InvalidDuration
    );
    require!(
        term_rate_bps <= bounds.max_term_rate_bps,
        ErrorCode::InvalidInterestRate
    );

    let raw = raw_value(collateral, price_units)?;
    let buffered = buffered_value(raw, buffer_bps)?;
    let limit = ltv_limit(buffered, ltv_bps)?;
    let eligible = eligible_limit(limit, bounds.max_principal);
    require!(principal <= eligible, ErrorCode::LtvExceeded);

    let interest = whole_term_interest(principal, term_rate_bps)?;
    let fee = protocol_fee(principal, fee_bps)?;
    let repayment = repayment_total(principal, interest, fee)?;

    Ok(TermsV1 {
        version: TERMS_VERSION,
        collateral_amount: collateral,
        principal,
        term_rate_bps,
        interest,
        fee_bps,
        fee,
        duration_seconds,
        repayment_total: repayment,
    })
}

/// Compare every TermsV1 field exactly. Any stale or tampered field fails.
pub fn assert_terms_match(expected: &TermsV1, actual: &TermsV1) -> Result<()> {
    require!(expected == actual, ErrorCode::TermsMismatch);
    Ok(())
}
