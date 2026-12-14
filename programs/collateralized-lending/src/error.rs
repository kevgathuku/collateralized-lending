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
    #[msg("Invalid request or loan state for this action")]
    InvalidState,
    #[msg("Expected request ID does not match the market counter")]
    RequestIdMismatch,
    #[msg("Market is paused for this action")]
    MarketPaused,
    #[msg("Collateral mint or account profile is not permitted")]
    InvalidCollateralProfile,
    #[msg("Recorded collateral is not secured in the vault")]
    CollateralNotSecured,
    #[msg("Funding window has expired")]
    RequestExpired,
    #[msg("Drawdown window has expired")]
    DrawdownExpired,
    #[msg("Drawdown window is still open")]
    DrawdownWindowOpen,
    #[msg("Repayment window has expired")]
    RepaymentExpired,
    #[msg("Loan has not matured")]
    LoanNotMatured,
    #[msg("No usable oracle observation for this market")]
    OracleUnavailable,
    #[msg("Oracle observation is older than the maximum age")]
    OracleStale,
    #[msg("This entitlement has already been resolved")]
    AlreadyClaimed,
    #[msg("No borrower surplus is available")]
    NoSurplus,
    #[msg("Payout destination is not the recipient's canonical token account")]
    InvalidDestination,
    #[msg("Repayment does not match the stored debt")]
    InvalidRepaymentAmount,
    #[msg("Sale proceeds are below the effective minimum")]
    InsufficientProceeds,
    #[msg("Loan has unresolved obligations")]
    OutstandingObligations,
}
