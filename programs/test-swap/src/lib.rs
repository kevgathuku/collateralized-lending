use anchor_lang::prelude::*;
use anchor_spl::token::Token;
use anchor_spl::token_2022::Token2022;
use anchor_spl::token_interface::{Mint, TokenAccount};

pub mod constants;
pub mod error;
pub mod state;
pub mod token_profile;

pub use constants::*;
pub use error::ErrorCode;
pub use state::*;
pub use token_profile::*;

#[cfg(not(devnet_program_id))]
declare_id!("94vFGPDXD3uMvwjpgobtqUXGU3gVYVuTxEGnVdGPbhh5");
#[cfg(devnet_program_id)]
declare_id!(Pubkey::from_str_const(env!("TEST_SWAP_PROGRAM_ID")));

#[program]
pub mod test_swap {
    use super::*;

    /// VX-01: initialize the venue, authority and both reserve PDAs.
    /// Only succeeds for the pinned mock-mint profile; the signer becomes
    /// the stored operator (validated against the deployment manifest by the
    /// lending program at market setup).
    pub fn init_venue(ctx: Context<InitVenue>, venue_id: u64) -> Result<()> {
        let operator = ctx.accounts.operator.key();
        validate_mock_mint(
            &ctx.accounts.collateral_mint,
            &TOKEN_2022_PROGRAM,
            &operator,
        )?;
        validate_mock_mint(&ctx.accounts.usdc_mint, &CLASSIC_TOKEN_PROGRAM, &operator)?;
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

        let venue = &mut ctx.accounts.venue;
        venue.schema_version = 1;
        venue.venue_id = venue_id;
        venue.operator = operator;
        venue.collateral_mint = ctx.accounts.collateral_mint.key();
        venue.usdc_mint = ctx.accounts.usdc_mint.key();
        venue.collateral_token_program = TOKEN_2022_PROGRAM;
        venue.usdc_token_program = CLASSIC_TOKEN_PROGRAM;
        venue.authority = ctx.accounts.authority.key();
        venue.collateral_reserve = ctx.accounts.collateral_reserve.key();
        venue.usdc_reserve = ctx.accounts.usdc_reserve.key();
        venue.rent_payer = ctx.accounts.payer.key();
        venue.price_units = INITIAL_PRICE_UNITS;
        venue.bump = ctx.bumps.venue;
        venue.authority_bump = ctx.bumps.authority;
        venue.collateral_reserve_bump = ctx.bumps.collateral_reserve;
        venue.usdc_reserve_bump = ctx.bumps.usdc_reserve;
        Ok(())
    }

    /// VX-02: operator-only price update. Only the price changes.
    pub fn set_price(ctx: Context<SetPrice>, price_units: u64) -> Result<()> {
        require!(price_units <= MAX_PRICE_UNITS, ErrorCode::InvalidAmount);
        ctx.accounts.venue.price_units = price_units;
        Ok(())
    }

    /// VX-03: swap exact collateral for floor-priced USDC through real token
    /// CPIs. Fails atomically on insufficient inventory or below-minimum
    /// output; a failed swap moves nothing.
    pub fn swap(ctx: Context<Swap>, collateral_units: u64, minimum_out: u64) -> Result<()> {
        let venue_key = ctx.accounts.venue.key();
        require!(collateral_units > 0, ErrorCode::InvalidAmount);
        require_keys_eq!(
            *ctx.accounts.collateral_source.to_account_info().owner,
            ctx.accounts.venue.collateral_token_program,
            ErrorCode::InvalidTokenProgram
        );
        require_keys_eq!(
            *ctx.accounts.usdc_destination.to_account_info().owner,
            ctx.accounts.venue.usdc_token_program,
            ErrorCode::InvalidTokenProgram
        );
        {
            let source_info = ctx.accounts.collateral_source.to_account_info();
            let source_data = source_info.try_borrow_data()?;
            require!(
                token_account_extensions_ok(&source_data),
                ErrorCode::InvalidAccount
            );
        }

        let output = (collateral_units as u128)
            .checked_mul(ctx.accounts.venue.price_units as u128)
            .and_then(|v| v.checked_div(QUOTE_SCALE))
            .and_then(|v| u64::try_from(v).ok())
            .ok_or(error!(ErrorCode::ArithmeticError))?;
        require!(output >= minimum_out, ErrorCode::OutputBelowMinimum);

        let reserve_before = ctx.accounts.collateral_reserve.amount;
        let usdc_before = ctx.accounts.usdc_reserve.amount;
        require!(usdc_before >= output, ErrorCode::InsufficientReserves);

        // Exact collateral debit via the Token-2022 program.
        let cpi_accounts = anchor_spl::token_2022::TransferChecked {
            from: ctx.accounts.collateral_source.to_account_info(),
            mint: ctx.accounts.collateral_mint.to_account_info(),
            to: ctx.accounts.collateral_reserve.to_account_info(),
            authority: ctx.accounts.source_authority.to_account_info(),
        };
        let cpi_ctx = CpiContext::new(ctx.accounts.collateral_token_program.key(), cpi_accounts);
        anchor_spl::token_2022::transfer_checked(
            cpi_ctx,
            collateral_units,
            ctx.accounts.collateral_mint.decimals,
        )?;

        // Exact USDC credit signed by the venue authority PDA.
        let authority_bump = ctx.accounts.venue.authority_bump;
        let authority_seeds: &[&[u8]] =
            &[VENUE_AUTHORITY_SEED, venue_key.as_ref(), &[authority_bump]];
        let cpi_accounts = anchor_spl::token::TransferChecked {
            from: ctx.accounts.usdc_reserve.to_account_info(),
            mint: ctx.accounts.usdc_mint.to_account_info(),
            to: ctx.accounts.usdc_destination.to_account_info(),
            authority: ctx.accounts.authority.to_account_info(),
        };
        let signer_seeds = &[authority_seeds];
        let cpi_ctx = CpiContext::new_with_signer(
            ctx.accounts.usdc_token_program.key(),
            cpi_accounts,
            signer_seeds,
        );
        anchor_spl::token::transfer_checked(cpi_ctx, output, ctx.accounts.usdc_mint.decimals)?;

        // Exact transfer postconditions: no partial debit or credit.
        ctx.accounts.collateral_reserve.reload()?;
        require!(
            ctx.accounts.collateral_reserve.amount
                == reserve_before
                    .checked_add(collateral_units)
                    .ok_or(error!(ErrorCode::ArithmeticError))?,
            ErrorCode::InvalidAccount
        );
        ctx.accounts.usdc_reserve.reload()?;
        require!(
            ctx.accounts.usdc_reserve.amount
                == usdc_before
                    .checked_sub(output)
                    .ok_or(error!(ErrorCode::ArithmeticError))?,
            ErrorCode::InvalidAccount
        );
        Ok(())
    }
}

/// Pinned mock-mint profile: canonical program, six decimals, operator mint
/// authority, no freeze authority, no optional mint extensions.
fn validate_mock_mint(
    mint: &InterfaceAccount<Mint>,
    expected_program: &Pubkey,
    operator: &Pubkey,
) -> Result<()> {
    require_keys_eq!(
        *mint.to_account_info().owner,
        *expected_program,
        ErrorCode::InvalidMint
    );
    require!(mint.decimals == MINT_DECIMALS, ErrorCode::InvalidMint);
    require!(
        mint.to_account_info().data_len() == BASE_MINT_LEN,
        ErrorCode::InvalidMint
    );
    require!(
        Option::<Pubkey>::from(mint.mint_authority) == Some(*operator),
        ErrorCode::InvalidMint
    );
    require!(
        Option::<Pubkey>::from(mint.freeze_authority).is_none(),
        ErrorCode::InvalidMint
    );
    Ok(())
}

/// VX-01 accounts.
#[derive(Accounts)]
#[instruction(venue_id: u64)]
pub struct InitVenue<'info> {
    #[account(mut)]
    pub operator: Signer<'info>,
    #[account(mut)]
    pub payer: Signer<'info>,
    #[account(
        init,
        payer = payer,
        space = 8 + TestVenue::INIT_SPACE,
        seeds = [VENUE_SEED, &venue_id.to_le_bytes()],
        bump,
    )]
    pub venue: Account<'info, TestVenue>,
    /// CHECK: address-only PDA; signer for reserve CPIs.
    #[account(
        seeds = [VENUE_AUTHORITY_SEED, venue.key().as_ref()],
        bump,
    )]
    pub authority: UncheckedAccount<'info>,
    #[account(
        init,
        payer = payer,
        seeds = [COLLATERAL_RESERVE_SEED, venue.key().as_ref()],
        bump,
        token::mint = collateral_mint,
        token::authority = authority,
        token::token_program = collateral_token_program,
    )]
    pub collateral_reserve: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(
        init,
        payer = payer,
        seeds = [USDC_RESERVE_SEED, venue.key().as_ref()],
        bump,
        token::mint = usdc_mint,
        token::authority = authority,
        token::token_program = usdc_token_program,
    )]
    pub usdc_reserve: Box<InterfaceAccount<'info, TokenAccount>>,
    pub collateral_mint: Box<InterfaceAccount<'info, Mint>>,
    pub usdc_mint: Box<InterfaceAccount<'info, Mint>>,
    pub collateral_token_program: Program<'info, Token2022>,
    pub usdc_token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
    pub rent: Sysvar<'info, Rent>,
}

/// VX-02 accounts.
#[derive(Accounts)]
pub struct SetPrice<'info> {
    pub operator: Signer<'info>,
    #[account(
        mut,
        has_one = operator @ ErrorCode::Unauthorized,
        constraint = venue.schema_version == 1 @ ErrorCode::InvalidAccount,
    )]
    pub venue: Account<'info, TestVenue>,
}

/// VX-03 accounts.
#[derive(Accounts)]
pub struct Swap<'info> {
    pub source_authority: Signer<'info>,
    #[account(
        seeds = [VENUE_SEED, &venue.venue_id.to_le_bytes()],
        bump = venue.bump,
        constraint = venue.schema_version == 1 @ ErrorCode::InvalidAccount,
        has_one = collateral_mint,
        has_one = usdc_mint,
        has_one = collateral_token_program,
        has_one = usdc_token_program,
    )]
    pub venue: Account<'info, TestVenue>,
    /// CHECK: address-only PDA; signer for the USDC leg.
    #[account(
        seeds = [VENUE_AUTHORITY_SEED, venue.key().as_ref()],
        bump = venue.authority_bump,
    )]
    pub authority: UncheckedAccount<'info>,
    #[account(
        mut,
        token::mint = collateral_mint,
        token::authority = source_authority,
    )]
    pub collateral_source: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(
        mut,
        token::mint = usdc_mint,
    )]
    pub usdc_destination: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(
        mut,
        seeds = [COLLATERAL_RESERVE_SEED, venue.key().as_ref()],
        bump = venue.collateral_reserve_bump,
        token::mint = collateral_mint,
        token::authority = authority,
    )]
    pub collateral_reserve: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(
        mut,
        seeds = [USDC_RESERVE_SEED, venue.key().as_ref()],
        bump = venue.usdc_reserve_bump,
        token::mint = usdc_mint,
        token::authority = authority,
    )]
    pub usdc_reserve: Box<InterfaceAccount<'info, TokenAccount>>,
    pub collateral_mint: Box<InterfaceAccount<'info, Mint>>,
    pub usdc_mint: Box<InterfaceAccount<'info, Mint>>,
    pub collateral_token_program: Program<'info, Token2022>,
    pub usdc_token_program: Program<'info, Token>,
}
