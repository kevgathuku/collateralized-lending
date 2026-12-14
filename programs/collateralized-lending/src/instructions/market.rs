use anchor_lang::prelude::*;
use anchor_spl::token_interface::Mint;

use crate::{constants::*, error::ErrorCode, state::*};

/// IX-01: bootstrap-only market initialization. The signer must be the
/// deployment-authorized bootstrap key baked into the program; all role
/// identities start as that signer. Fails atomically when any pinned
/// identity, venue field, mint profile or limit is out of profile.
pub fn handle_init_market(
    ctx: Context<InitMarket>,
    market_id: u64,
    limits: InitLimitsV1,
) -> Result<()> {
    require_keys_eq!(
        ctx.accounts.bootstrap.key(),
        BOOTSTRAP_AUTHORITY,
        ErrorCode::Unauthorized
    );
    // No explicit re-init check: the `init` constraint above already fails
    // the second creation, so a MarketAlreadyInitialized branch here would
    // be unreachable.
    limits.validate()?;
    validate_mock_mint(
        &ctx.accounts.collateral_mint,
        TOKEN_2022_PROGRAM,
        ctx.accounts.bootstrap.key(),
    )?;
    validate_mock_mint(
        &ctx.accounts.usdc_mint,
        CLASSIC_TOKEN_PROGRAM,
        ctx.accounts.bootstrap.key(),
    )?;
    require_keys_eq!(
        ctx.accounts.collateral_token_program.key(),
        TOKEN_2022_PROGRAM,
        ErrorCode::InvalidTokenProgram
    );
    require_keys_eq!(
        ctx.accounts.usdc_token_program.key(),
        CLASSIC_TOKEN_PROGRAM,
        ErrorCode::InvalidTokenProgram
    );
    require_keys_eq!(
        ctx.accounts.test_swap_program.key(),
        test_swap::ID,
        ErrorCode::InvalidVenue
    );
    require!(
        ctx.accounts.test_swap_program.executable,
        ErrorCode::InvalidVenue
    );
    require_keys_eq!(
        ctx.accounts.issuer.key(),
        ctx.accounts.bootstrap.key(),
        ErrorCode::Unauthorized
    );
    require_keys_eq!(
        ctx.accounts.oracle_publisher.key(),
        ctx.accounts.bootstrap.key(),
        ErrorCode::Unauthorized
    );
    require_keys_eq!(
        ctx.accounts.treasury.key(),
        ctx.accounts.bootstrap.key(),
        ErrorCode::Unauthorized
    );
    let venue = &ctx.accounts.test_venue;
    require_keys_eq!(
        venue.operator,
        ctx.accounts.bootstrap.key(),
        ErrorCode::InvalidVenue
    );
    require_keys_eq!(
        venue.collateral_mint,
        ctx.accounts.collateral_mint.key(),
        ErrorCode::InvalidVenue
    );
    require_keys_eq!(
        venue.usdc_mint,
        ctx.accounts.usdc_mint.key(),
        ErrorCode::InvalidVenue
    );
    require_keys_eq!(
        venue.collateral_token_program,
        TOKEN_2022_PROGRAM,
        ErrorCode::InvalidVenue
    );
    require_keys_eq!(
        venue.usdc_token_program,
        CLASSIC_TOKEN_PROGRAM,
        ErrorCode::InvalidVenue
    );
    require_keys_eq!(
        venue.authority,
        ctx.accounts.test_venue_authority.key(),
        ErrorCode::InvalidVenue
    );
    require_keys_eq!(
        venue.collateral_reserve,
        ctx.accounts.collateral_reserve.key(),
        ErrorCode::InvalidVenue
    );
    require_keys_eq!(
        venue.usdc_reserve,
        ctx.accounts.usdc_reserve.key(),
        ErrorCode::InvalidVenue
    );

    let market = &mut ctx.accounts.market;
    market.schema_version = MARKET_SCHEMA_VERSION;
    market.market_id = market_id;
    market.admin = ctx.accounts.bootstrap.key();
    market.mock_issuer = ctx.accounts.issuer.key();
    market.oracle_publisher = ctx.accounts.oracle_publisher.key();
    market.treasury_wallet = ctx.accounts.treasury.key();
    market.collateral_mint = ctx.accounts.collateral_mint.key();
    market.usdc_mint = ctx.accounts.usdc_mint.key();
    market.collateral_token_program = TOKEN_2022_PROGRAM;
    market.usdc_token_program = CLASSIC_TOKEN_PROGRAM;
    market.oracle = ctx.accounts.oracle.key();
    market.swap_program = test_swap::ID;
    market.venue = venue.key();
    market.rent_payer = ctx.accounts.bootstrap.key();
    market.collateral_decimals = MINT_DECIMALS;
    market.usdc_decimals = MINT_DECIMALS;
    market.limits = limits;
    market.request_seq = 0;
    market.fee_bps = INITIAL_FEE_BPS;
    market.max_ltv_bps = INITIAL_MAX_LTV_BPS;
    market.volatility_buffer_bps = INITIAL_VOLATILITY_BUFFER_BPS;
    market.paused = false;
    market.funding_window_seconds = FUNDING_WINDOW_SECONDS;
    market.drawdown_window_seconds = DRAWDOWN_WINDOW_SECONDS;
    market.oracle_max_age_seconds = MAX_ORACLE_AGE_SECONDS;
    market.max_confidence_bps = MAX_CONFIDENCE_BPS;
    market.max_price_units = MAX_PRICE_UNITS;
    market.min_proceeds_bps = LIQUIDATION_RATIO_BPS;
    market.bump = ctx.bumps.market;

    let oracle = &mut ctx.accounts.oracle;
    oracle.schema_version = ORACLE_SCHEMA_VERSION;
    oracle.market = market.key();
    oracle.publisher = ctx.accounts.oracle_publisher.key();
    oracle.rent_payer = ctx.accounts.bootstrap.key();
    oracle.price_units = INITIAL_PRICE_UNITS;
    oracle.confidence_units = 0;
    oracle.published_at = Clock::get()?.unix_timestamp;
    oracle.has_observation = true;
    oracle.bump = ctx.bumps.oracle;
    Ok(())
}

/// IX-02: admin-only mutable configuration. Only fee/LTV/buffer/pause change,
/// atomically; every other field is pinned.
pub fn handle_set_market_params(
    ctx: Context<SetMarketParams>,
    fee_bps: u16,
    max_ltv_bps: u16,
    volatility_buffer_bps: u16,
    paused: bool,
) -> Result<()> {
    require!(
        fee_bps <= ctx.accounts.market.limits.max_fee_bps,
        ErrorCode::InvalidConfiguration
    );
    require!(max_ltv_bps <= 10_000, ErrorCode::InvalidConfiguration);
    require!(
        volatility_buffer_bps <= 10_000,
        ErrorCode::InvalidConfiguration
    );
    let market = &mut ctx.accounts.market;
    market.fee_bps = fee_bps;
    market.max_ltv_bps = max_ltv_bps;
    market.volatility_buffer_bps = volatility_buffer_bps;
    market.paused = paused;
    Ok(())
}

/// IX-03: admin-only pause setter, idempotent; no other field changes.
pub fn handle_set_paused(ctx: Context<SetMarketParams>, paused: bool) -> Result<()> {
    ctx.accounts.market.paused = paused;
    Ok(())
}

/// IX-06: pinned-publisher oracle update. Chain time is assigned by the
/// program; invalid observations fail without touching the prior one.
pub fn handle_refresh_oracle(
    ctx: Context<RefreshOracle>,
    price_units: u64,
    confidence_units: u64,
) -> Result<()> {
    require_keys_eq!(
        ctx.accounts.oracle_publisher.key(),
        ctx.accounts.market.oracle_publisher,
        ErrorCode::Unauthorized
    );
    require!(
        price_units > 0 && price_units <= ctx.accounts.market.max_price_units,
        ErrorCode::OracleInvalid
    );
    // Cross-multiplied so no flooring admits e.g. 100.9 bps as 100:
    // conf * 10_000 <= price * max.
    require!(
        (confidence_units as u128)
            .checked_mul(10_000)
            .and_then(|left| {
                (price_units as u128)
                    .checked_mul(ctx.accounts.market.max_confidence_bps as u128)
                    .map(|right| left <= right)
            })
            .unwrap_or(false),
        ErrorCode::OracleInvalid
    );
    let oracle = &mut ctx.accounts.oracle;
    oracle.price_units = price_units;
    oracle.confidence_units = confidence_units;
    oracle.published_at = Clock::get()?.unix_timestamp;
    Ok(())
}

#[derive(Accounts)]
#[instruction(market_id: u64)]
pub struct InitMarket<'info> {
    #[account(mut)]
    pub bootstrap: Signer<'info>,
    #[account(
        init,
        payer = bootstrap,
        space = 8 + Market::INIT_SPACE,
        seeds = [MARKET_SEED, &market_id.to_le_bytes()],
        bump
    )]
    pub market: Account<'info, Market>,
    #[account(
        init,
        payer = bootstrap,
        space = 8 + TestOracle::INIT_SPACE,
        seeds = [ORACLE_SEED, market.key().as_ref()],
        bump
    )]
    pub oracle: Account<'info, TestOracle>,
    pub collateral_mint: InterfaceAccount<'info, Mint>,
    pub usdc_mint: InterfaceAccount<'info, Mint>,
    /// CHECK: compared against the canonical Token-2022 program ID.
    pub collateral_token_program: UncheckedAccount<'info>,
    /// CHECK: compared against the canonical classic SPL program ID.
    pub usdc_token_program: UncheckedAccount<'info>,
    /// CHECK: single-operator deployment profile; must equal the bootstrap
    /// signer. Stored as the expected mock-mint authority.
    pub issuer: UncheckedAccount<'info>,
    /// CHECK: single-operator deployment profile; must equal the bootstrap
    /// signer. Stored as the pinned oracle publisher.
    pub oracle_publisher: UncheckedAccount<'info>,
    /// CHECK: single-operator deployment profile; must equal the bootstrap
    /// signer. Stored as the pinned fee-destination wallet.
    pub treasury: UncheckedAccount<'info>,
    /// CHECK: compared against the pinned test-swap program ID and must be
    /// executable; the venue account below is owner-checked by Anchor.
    pub test_swap_program: UncheckedAccount<'info>,
    #[account(constraint = test_venue.schema_version == 1 @ ErrorCode::InvalidAccount)]
    pub test_venue: Account<'info, test_swap::TestVenue>,
    /// CHECK: PDA re-derived from the venue; must equal the venue authority.
    pub test_venue_authority: UncheckedAccount<'info>,
    /// CHECK: PDA re-derived from the venue; must equal the collateral reserve.
    pub collateral_reserve: UncheckedAccount<'info>,
    /// CHECK: PDA re-derived from the venue; must equal the USDC reserve.
    pub usdc_reserve: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct SetMarketParams<'info> {
    pub admin: Signer<'info>,
    #[account(
        mut,
        seeds = [MARKET_SEED, &market.market_id.to_le_bytes()],
        bump = market.bump,
        has_one = admin @ ErrorCode::Unauthorized,
        constraint = market.schema_version == MARKET_SCHEMA_VERSION @ ErrorCode::InvalidAccount
    )]
    pub market: Account<'info, Market>,
}

#[derive(Accounts)]
pub struct RefreshOracle<'info> {
    pub oracle_publisher: Signer<'info>,
    #[account(
        seeds = [MARKET_SEED, &market.market_id.to_le_bytes()],
        bump = market.bump,
        has_one = oracle_publisher @ ErrorCode::Unauthorized,
        constraint = market.schema_version == MARKET_SCHEMA_VERSION @ ErrorCode::InvalidAccount
    )]
    pub market: Account<'info, Market>,
    #[account(
        mut,
        seeds = [ORACLE_SEED, market.key().as_ref()],
        bump = oracle.bump,
        constraint = oracle.schema_version == ORACLE_SCHEMA_VERSION @ ErrorCode::OracleUnavailable
    )]
    pub oracle: Account<'info, TestOracle>,
}
