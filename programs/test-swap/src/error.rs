use anchor_lang::prelude::*;

#[error_code]
pub enum ErrorCode {
    #[msg("Only the venue operator can perform this action")]
    Unauthorized,
    #[msg("Invalid venue configuration")]
    InvalidConfiguration,
    #[msg("Invalid mint")]
    InvalidMint,
    #[msg("Invalid token program")]
    InvalidTokenProgram,
    #[msg("Invalid account")]
    InvalidAccount,
    #[msg("Invalid amount")]
    InvalidAmount,
    #[msg("Arithmetic overflow")]
    ArithmeticError,
    #[msg("Insufficient reserve inventory")]
    InsufficientReserves,
    #[msg("Output below caller minimum")]
    OutputBelowMinimum,
}
