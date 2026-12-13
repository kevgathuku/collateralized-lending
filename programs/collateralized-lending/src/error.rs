use anchor_lang::prelude::*;

#[error_code]
pub enum ErrorCode {
    #[msg("Only the counter authority can update this counter")]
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
}
