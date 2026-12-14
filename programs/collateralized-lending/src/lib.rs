pub mod constants;
pub mod error;
pub mod financial;
pub mod instructions;
pub mod lifecycle;
pub mod state;

use anchor_lang::prelude::*;

pub use constants::*;
pub use error::ErrorCode;
pub use financial::*;
pub use instructions::*;
pub use state::*;

#[cfg(not(devnet_program_id))]
declare_id!("Dk4rqKtP5ArGcRGHziScEAnoxDwWxYmXMtjV4wusxDNT");
#[cfg(devnet_program_id)]
declare_id!(Pubkey::from_str_const(env!("LENDING_PROGRAM_ID")));

/// Risk level: high. Market bootstrap pins custody-adjacent identities and
/// the executable liquidation venue; oracle observations gate new exposure.
#[program]
pub mod collateralized_lending {
    use super::*;

    /// IX-01: bootstrap-only market + oracle initialization.
    pub fn init_market(
        ctx: Context<InitMarket>,
        market_id: u64,
        limits: InitLimitsV1,
    ) -> Result<()> {
        crate::instructions::market::handle_init_market(ctx, market_id, limits)
    }

    /// IX-02: admin-only fee/LTV/buffer/pause update.
    pub fn set_market_params(
        ctx: Context<SetMarketParams>,
        fee_bps: u16,
        max_ltv_bps: u16,
        volatility_buffer_bps: u16,
        paused: bool,
    ) -> Result<()> {
        crate::instructions::market::handle_set_market_params(
            ctx,
            fee_bps,
            max_ltv_bps,
            volatility_buffer_bps,
            paused,
        )
    }

    /// IX-03: admin-only pause setter.
    pub fn set_paused(ctx: Context<SetMarketParams>, paused: bool) -> Result<()> {
        crate::instructions::market::handle_set_paused(ctx, paused)
    }

    /// IX-06: pinned-publisher oracle refresh with chain-assigned time.
    pub fn refresh_oracle(
        ctx: Context<RefreshOracle>,
        price_units: u64,
        confidence_units: u64,
    ) -> Result<()> {
        crate::instructions::market::handle_refresh_oracle(ctx, price_units, confidence_units)
    }

    /// IX-04: open an immutable borrow request against the current feed.
    pub fn create_request(
        ctx: Context<CreateRequest>,
        expected_request_id: u64,
        collateral_amount: u64,
        principal: u64,
        term_rate_bps: u16,
        duration_seconds: u64,
    ) -> Result<()> {
        crate::instructions::loans::handle_create_request(
            ctx,
            expected_request_id,
            collateral_amount,
            principal,
            term_rate_bps,
            duration_seconds,
        )
    }

    /// IX-05: borrower confirms exact TermsV1 and escrows collateral.
    pub fn accept_and_deposit(
        ctx: Context<AcceptAndDeposit>,
        expected_terms: TermsV1,
    ) -> Result<()> {
        crate::instructions::loans::handle_accept_and_deposit(ctx, expected_terms)
    }

    /// IX-07: cancel an Open draft or an Accepted unfunded loan.
    pub fn close_request(ctx: Context<CloseRequest>) -> Result<()> {
        crate::instructions::loans::handle_close_request(ctx)
    }

    /// IX-08: lender funds an Accepted loan and receives the receipt.
    pub fn fund_loan(ctx: Context<FundLoan>, expected_terms: TermsV1) -> Result<()> {
        crate::instructions::loans::handle_fund_loan(ctx, expected_terms)
    }

    /// IX-09: recorded borrower draws the funded principal.
    pub fn draw_down(ctx: Context<DrawDown>, expected_terms: TermsV1) -> Result<()> {
        crate::instructions::loans::handle_draw_down(ctx, expected_terms)
    }
    /// IX-10: return expired undrawn principal and collateral.
    pub fn refund_expired(ctx: Context<RefundExpired>) -> Result<()> {
        handle_refund_expired(ctx.accounts)
    }

    /// IX-11: collect the fixed debt and return the recorded collateral.
    pub fn repay(ctx: Context<Repay>) -> Result<()> {
        handle_repay(ctx.accounts)
    }

    /// IX-12: original lender claims repayment.
    pub fn claim_repay(ctx: Context<ClaimRecovery>) -> Result<()> {
        handle_claim_repay(ctx.accounts)
    }

    /// IX-14: original lender claims liquidation recovery.
    pub fn claim_proceeds(ctx: Context<ClaimRecovery>) -> Result<()> {
        handle_claim_proceeds(ctx.accounts)
    }

    /// IX-15: borrower claims liquidation surplus.
    pub fn claim_surplus(ctx: Context<ClaimRecovery>) -> Result<()> {
        handle_claim_surplus(ctx.accounts)
    }
    /// IX-16: anyone may mark an overdue Active loan Defaulted.
    pub fn mark_default(ctx: Context<MarkDefault>) -> Result<()> {
        handle_mark_default(ctx.accounts)
    }
    /// IX-13: the original lender sells the loan's recorded collateral.
    pub fn settle_default(ctx: Context<SettleDefault>, min_proceeds: u64) -> Result<()> {
        handle_settle_default(ctx.accounts, min_proceeds)
    }

    /// IX-17: sweep donations and close resolved protocol accounts.
    pub fn close_resolved(ctx: Context<CloseResolved>) -> Result<()> {
        handle_close_resolved(ctx.accounts)
    }
}
