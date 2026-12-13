//! Shared fixtures for financial-math requirement tests (REQ-13/14/50/51/52).
#![allow(dead_code)]

use collateralized_lending::financial::*;

// Anchor assigns custom error codes sequentially from 6000 in declaration
// order (see src/error.rs).
pub const CODE_INVALID_AMOUNT: u32 = 6002;
pub const CODE_INVALID_DURATION: u32 = 6003;
pub const CODE_INVALID_RATE: u32 = 6004;
pub const CODE_INVALID_CONFIG: u32 = 6005;
pub const CODE_LTV_EXCEEDED: u32 = 6006;
pub const CODE_TERMS_MISMATCH: u32 = 6007;
pub const CODE_ARITHMETIC: u32 = 6008;

pub fn code_of<T>(r: anchor_lang::Result<T>) -> Option<u32> {
    r.err().and_then(|e| match e {
        anchor_lang::error::Error::AnchorError(ae) => Some(ae.error_code_number),
        anchor_lang::error::Error::ProgramError(_) => None,
    })
}

/// Spec example: 100 Mock SPCX at 125 Mock USDC, 10% buffer, 50% LTV.
pub fn full_bounds() -> QuoteBounds {
    QuoteBounds {
        min_principal: MIN_PRINCIPAL,
        max_principal: MAX_PRINCIPAL,
        min_duration_seconds: MIN_DURATION_SECONDS,
        max_duration_seconds: MAX_DURATION_SECONDS,
        max_term_rate_bps: MAX_TERM_RATE_BPS,
    }
}

/// Tighter test-market bounds, still within the devnet profile.
pub fn tight_bounds() -> QuoteBounds {
    QuoteBounds {
        min_principal: 2_000_000,
        max_principal: 5_000_000_000,
        min_duration_seconds: 120,
        max_duration_seconds: 86_400,
        max_term_rate_bps: 5_000,
    }
}

pub fn spec_quote() -> anchor_lang::Result<TermsV1> {
    quote_terms(
        &full_bounds(),
        100_000_000,   // Q: 100 SPCX in base units
        5_625_000_000, // P: 5,625 USDC max eligible
        125_000_000,   // X: 125 USDC per whole SPCX
        1_000,         // B: 10% buffer
        5_000,         // L: 50% LTV
        100,           // R: 100 bps term interest
        50,            // F: 50 bps fee
        3_600,
    )
}

pub fn next_rng(seed: &mut u64) -> u64 {
    *seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *seed
}
