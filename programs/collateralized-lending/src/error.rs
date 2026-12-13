use anchor_lang::prelude::*;

#[error_code]
pub enum ErrorCode {
    #[msg("Only the authorized admin can perform this action")]
    Unauthorized,
    #[msg("Counter has reached the maximum value")]
    CounterOverflow,
    #[msg("Invalid amount")]
    InvalidAmount,
    #[msg("Invalid duration")]
    InvalidDuration,
    #[msg("Invalid interest rate")]
    InvalidInterestRate,
    #[msg("Invalid configuration")]
    InvalidConfiguration,
    #[msg("Principal exceeds LTV or market cap")]
    LtvExceeded,
    #[msg("Expected terms do not match recomputed terms")]
    TermsMismatch,
    #[msg("Arithmetic overflow")]
    ArithmeticError,
    // Appended after the tei slice so existing numeric codes never shift.
    #[msg("Market is already initialized")]
    MarketAlreadyInitialized,
    #[msg("Invalid mint")]
    InvalidMint,
    #[msg("Invalid token program")]
    InvalidTokenProgram,
    #[msg("Invalid venue")]
    InvalidVenue,
    #[msg("Invalid account")]
    InvalidAccount,
    #[msg("Invalid oracle observation")]
    OracleInvalid,
}
