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

declare_id!("Dk4rqKtP5ArGcRGHziScEAnoxDwWxYmXMtjV4wusxDNT");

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
}
