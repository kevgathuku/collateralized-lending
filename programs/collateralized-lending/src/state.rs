use anchor_lang::prelude::*;
use anchor_spl::token_interface::Mint;

use crate::constants::*;

/// Versioned market record. Immutable identities pin the deployment profile;
/// only fee, LTV, buffer and pause change after bootstrap. PDA seeds:
/// `[b"market", market_id_le]` under the lending program.
#[account]
#[derive(InitSpace)]
pub struct Market {
    pub schema_version: u8,
    pub market_id: u64,
    /// Deployment-authorized bootstrap key; the initial admin.
    pub bootstrap_admin: Pubkey,
    /// Only this key may change fee/LTV/buffer/pause.
    pub admin: Pubkey,
    /// Only this key may publish oracle observations.
    pub publisher: Pubkey,
    /// Expected mock-mint authority for new exposure.
    pub mock_issuer: Pubkey,
    /// Expected test-venue operator.
    pub venue_operator: Pubkey,
    /// Fee destination wallet; the canonical USDC ATA is derived from it.
    pub treasury: Pubkey,
    pub collateral_mint: Pubkey,
    pub usdc_mint: Pubkey,
    pub collateral_token_program: Pubkey,
    pub usdc_token_program: Pubkey,
    pub test_swap_program: Pubkey,
    pub test_venue: Pubkey,
    pub test_venue_authority: Pubkey,
    pub collateral_reserve: Pubkey,
    pub usdc_reserve: Pubkey,
    /// Monotonic request counter; IDs start at 0 and are never reused.
    pub request_seq: u64,
    pub min_duration_seconds: u64,
    pub max_duration_seconds: u64,
    pub min_principal: u64,
    pub max_principal: u64,
    pub max_collateral: u64,
    pub max_term_rate_bps: u16,
    pub max_fee_bps: u16,
    pub fee_bps: u16,
    pub max_ltv_bps: u16,
    pub volatility_buffer_bps: u16,
    pub paused: bool,
    pub funding_window_seconds: u64,
    pub drawdown_window_seconds: u64,
    pub max_oracle_age_seconds: u64,
    pub max_confidence_bps: u16,
    pub max_price_units: u64,
    pub liquidation_ratio_bps: u16,
    pub bump: u8,
    /// Payer refunded if the market were ever closed; markets are never
    /// closed in this version, but rent attribution stays explicit.
    pub rent_payer: Pubkey,
}

/// Lending-program-owned price observation. PDA seeds:
/// `[b"oracle", market]` under the lending program. The publisher never
/// supplies the timestamp; the program assigns chain time on update.
#[account]
#[derive(InitSpace)]
pub struct TestOracle {
    pub schema_version: u8,
    pub market: Pubkey,
    pub price_units: u64,
    pub confidence_units: u64,
    pub published_at: i64,
    pub bump: u8,
}

/// Bounds supplied to IX-01. May tighten the fixed devnet profile but never
/// exceed it; minima cannot go below the listed floors.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq)]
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
