use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token, token_2022,
    token_interface::{Mint, TokenInterface},
};
use test_swap::{program::TestSwap, TestVenue};

use super::loans::*;
use crate::{
    constants::*,
    error::ErrorCode,
    financial::{ltv_limit, raw_value},
    lifecycle::Action,
    state::*,
};

#[derive(Accounts)]
pub struct MarkDefault<'info> {
    pub caller: Signer<'info>,
    #[account(seeds = [MARKET_SEED, &market.market_id.to_le_bytes()], bump = market.bump,
        constraint = market.schema_version == MARKET_SCHEMA_VERSION @ ErrorCode::InvalidAccount
    )]
    pub market: Box<Account<'info, Market>>,
    #[account(
        mut, seeds = [LOAN_SEED, loan.request.as_ref()], bump = loan.bump,
        has_one = market @ ErrorCode::InvalidAccount,
        constraint = loan.schema_version == 1 @ ErrorCode::InvalidAccount
    )]
    pub loan: Box<Account<'info, Loan>>,
}

pub fn handle_mark_default(accounts: &mut MarkDefault) -> Result<()> {
    let next = resume_loan(&accounts.loan)?
        .transition(Action::MarkDefault, Clock::get()?.unix_timestamp)
        .map_err(map_lifecycle_error)?;
    accounts.loan.state = next.state().into();
    Ok(())
}

#[derive(Accounts)]
pub struct SettleDefault<'info> {
    pub custody: RecoveryUsdc<'info>,
    #[account(
        address = custody.market.oracle @ ErrorCode::OracleUnavailable,
        seeds = [ORACLE_SEED, custody.market.key().as_ref()], bump = oracle.bump,
        constraint = oracle.publisher == custody.market.oracle_publisher @ ErrorCode::OracleUnavailable,
        constraint = oracle.schema_version == ORACLE_SCHEMA_VERSION @ ErrorCode::OracleUnavailable
    )]
    pub oracle: Box<Account<'info, TestOracle>>,
    /// CHECK: address, seeds, token program, mint and authority are checked before the swap.
    #[account(
        mut, address = custody.loan.collateral_vault @ ErrorCode::InvalidAccount,
        seeds = [COLLATERAL_VAULT_SEED, custody.loan.key().as_ref()],
        bump = custody.loan.collateral_vault_bump
    )]
    pub collateral_vault: UncheckedAccount<'info>,
    #[account(
        address = custody.market.collateral_mint @ ErrorCode::InvalidMint,
        owner = TOKEN_2022_PROGRAM @ ErrorCode::InvalidTokenProgram,
        constraint = collateral_mint.decimals == custody.market.collateral_decimals @ ErrorCode::InvalidMint
    )]
    pub collateral_mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(address = custody.market.collateral_token_program @ ErrorCode::InvalidTokenProgram)]
    pub collateral_token_program: Program<'info, token_2022::Token2022>,
    #[account(address = custody.market.swap_program @ ErrorCode::InvalidVenue)]
    pub swap_program: Program<'info, TestSwap>,
    #[account(
        address = custody.market.venue @ ErrorCode::InvalidVenue,
        seeds = [test_swap::VENUE_SEED, &venue.venue_id.to_le_bytes()],
        bump = venue.bump, seeds::program = swap_program.key(),
        constraint = venue.operator == custody.market.admin @ ErrorCode::InvalidVenue,
        has_one = collateral_mint @ ErrorCode::InvalidVenue,
        constraint = venue.usdc_mint == custody.usdc_mint.key() @ ErrorCode::InvalidVenue,
        has_one = collateral_token_program @ ErrorCode::InvalidVenue,
        constraint = venue.usdc_token_program == custody.usdc_token_program.key() @ ErrorCode::InvalidVenue,
        constraint = venue.schema_version == 1 @ ErrorCode::InvalidAccount
    )]
    pub venue: Box<Account<'info, TestVenue>>,
    /// CHECK: TestVenue's address-only signing PDA.
    #[account(
        address = venue.authority @ ErrorCode::InvalidVenue,
        seeds = [test_swap::VENUE_AUTHORITY_SEED, venue.key().as_ref()],
        bump = venue.authority_bump, seeds::program = swap_program.key()
    )]
    pub venue_authority: UncheckedAccount<'info>,
    /// CHECK: pinned reserve PDA. Its token account is validated by the swap program.
    #[account(
        mut, address = venue.collateral_reserve @ ErrorCode::InvalidVenue,
        seeds = [test_swap::COLLATERAL_RESERVE_SEED, venue.key().as_ref()],
        bump = venue.collateral_reserve_bump, seeds::program = swap_program.key()
    )]
    pub collateral_reserve: UncheckedAccount<'info>,
    /// CHECK: pinned reserve PDA. Its token account is validated by the swap program.
    #[account(
        mut, address = venue.usdc_reserve @ ErrorCode::InvalidVenue,
        seeds = [test_swap::USDC_RESERVE_SEED, venue.key().as_ref()],
        bump = venue.usdc_reserve_bump, seeds::program = swap_program.key()
    )]
    pub usdc_reserve: UncheckedAccount<'info>,
    /// CHECK: recorded fee recipient.
    #[account(address = custody.market.treasury_wallet @ ErrorCode::InvalidDestination)]
    pub treasury: UncheckedAccount<'info>,
    /// CHECK: canonical treasury ATA. Created by the lender when the fee is positive.
    #[account(mut)]
    pub treasury_usdc_ata: UncheckedAccount<'info>,
}

pub fn handle_settle_default(accounts: &mut SettleDefault, min_proceeds: u64) -> Result<()> {
    let custody = &mut accounts.custody;
    let loan = &custody.loan;
    require!(
        loan.original_lender == Some(custody.actor.key()),
        ErrorCode::Unauthorized
    );
    require!(loan.state == LoanState::Defaulted, ErrorCode::InvalidState);

    let lifecycle = resume_loan(loan)?;
    let now = Clock::get()?.unix_timestamp;
    let market = &custody.market;
    let price = current_price(&market.key(), market, &accounts.oracle, now)?;
    let terms = loan.terms;
    let raw = raw_value(terms.collateral_amount, price)?;
    let minimum = min_proceeds.max(ltv_limit(raw, market.min_proceeds_bps)?);
    // A venue error aborts the CPI. Check its deterministic quote for the lending error code.
    require!(
        raw_value(terms.collateral_amount, accounts.venue.price_units)? >= minimum,
        ErrorCode::InsufficientProceeds
    );
    let loan_key = loan.key();
    let seeds: &[&[u8]] = &[
        VAULT_AUTHORITY_SEED,
        loan_key.as_ref(),
        &[loan.authority_bump],
    ];
    require_keys_eq!(
        accounts.treasury_usdc_ata.key(),
        associated_token::get_associated_token_address_with_program_id(
            &accounts.treasury.key(),
            &custody.usdc_mint.key(),
            &custody.usdc_token_program.key(),
        ),
        ErrorCode::InvalidDestination
    );

    let collateral_before = check_collateral_vault(
        &accounts.collateral_vault,
        &accounts.collateral_mint.key(),
        &custody.vault_authority.key(),
    )?;
    require!(
        collateral_before >= terms.collateral_amount,
        ErrorCode::CollateralNotSecured
    );
    let usdc_before = custody.usdc_vault.amount;
    test_swap::cpi::swap(
        CpiContext::new_with_signer(
            accounts.swap_program.key(),
            test_swap::cpi::accounts::Swap {
                source_authority: custody.vault_authority.to_account_info(),
                venue: accounts.venue.to_account_info(),
                authority: accounts.venue_authority.to_account_info(),
                collateral_source: accounts.collateral_vault.to_account_info(),
                usdc_destination: custody.usdc_vault.to_account_info(),
                collateral_reserve: accounts.collateral_reserve.to_account_info(),
                usdc_reserve: accounts.usdc_reserve.to_account_info(),
                collateral_mint: accounts.collateral_mint.to_account_info(),
                usdc_mint: custody.usdc_mint.to_account_info(),
                collateral_token_program: accounts.collateral_token_program.to_account_info(),
                usdc_token_program: custody.usdc_token_program.to_account_info(),
            },
            &[seeds],
        ),
        terms.collateral_amount,
        minimum,
    )?;
    let collateral_after = check_collateral_vault(
        &accounts.collateral_vault,
        &accounts.collateral_mint.key(),
        &custody.vault_authority.key(),
    )?;
    require!(
        collateral_before.checked_sub(collateral_after) == Some(terms.collateral_amount),
        ErrorCode::InvalidAmount
    );
    custody.usdc_vault.reload()?;
    let proceeds = custody
        .usdc_vault
        .amount
        .checked_sub(usdc_before)
        .ok_or(error!(ErrorCode::InsufficientProceeds))?;
    require!(proceeds >= minimum, ErrorCode::InsufficientProceeds);

    let principal_paid = proceeds.min(terms.principal);
    let remaining = proceeds
        .checked_sub(principal_paid)
        .ok_or(ErrorCode::ArithmeticError)?;
    let interest_paid = remaining.min(terms.interest);
    let remaining = remaining
        .checked_sub(interest_paid)
        .ok_or(ErrorCode::ArithmeticError)?;
    let lender_entitlement = principal_paid
        .checked_add(interest_paid)
        .ok_or(ErrorCode::ArithmeticError)?;
    let fee_paid = remaining.min(terms.fee);
    let surplus = remaining
        .checked_sub(fee_paid)
        .ok_or(ErrorCode::ArithmeticError)?;
    let principal_loss = terms
        .principal
        .checked_sub(principal_paid)
        .ok_or(ErrorCode::ArithmeticError)?;
    let interest_loss = terms
        .interest
        .checked_sub(interest_paid)
        .ok_or(ErrorCode::ArithmeticError)?;
    let next = lifecycle
        .transition(
            Action::Liquidate {
                claims_pending: lender_entitlement > 0 || surplus > 0,
            },
            now,
        )
        .map_err(map_lifecycle_error)?;
    if fee_paid > 0 {
        custody.pay_usdc(&accounts.treasury_usdc_ata, &accounts.treasury, fee_paid)?;
    }

    let loan = &mut custody.loan;
    loan.state = next.state().into();
    loan.sale_proceeds = proceeds;
    loan.lender_entitlement = lender_entitlement;
    loan.principal_loss = principal_loss;
    loan.interest_loss = interest_loss;
    loan.lender_resolved = lender_entitlement == 0;
    loan.surplus = surplus;
    loan.surplus_resolved = surplus == 0;
    loan.fee_paid = fee_paid;
    loan.fee_resolved = true;
    loan.collateral_resolved = true;
    Ok(())
}

#[derive(Accounts)]
pub struct CloseResolved<'info> {
    #[account(mut)]
    pub caller: Signer<'info>,
    #[account(seeds = [MARKET_SEED, &market.market_id.to_le_bytes()], bump = market.bump,
        constraint = market.schema_version == MARKET_SCHEMA_VERSION @ ErrorCode::InvalidAccount
    )]
    pub market: Box<Account<'info, Market>>,
    #[account(
        mut, seeds = [REQUEST_SEED, market.key().as_ref(), &request.request_id.to_le_bytes()],
        bump = request.bump, has_one = market @ ErrorCode::InvalidAccount,
        close = request_rent_payer,
        constraint = request.schema_version == 1 @ ErrorCode::InvalidAccount
    )]
    pub request: Box<Account<'info, LoanRequest>>,
    /// CHECK: recorded rent payer, which need not sign.
    #[account(mut, address = request.rent_payer @ ErrorCode::InvalidAccount)]
    pub request_rent_payer: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
    pub associated_token_program: Program<'info, associated_token::AssociatedToken>,
    /// Loan and collateral custody accounts are omitted for cancelled drafts.
    #[account(mut,
        constraint = loan.schema_version == 1 @ ErrorCode::InvalidAccount
    )]
    pub loan: Option<Box<Account<'info, Loan>>>,
    /// CHECK: checked against the recorded loan rent payer.
    #[account(mut)]
    pub loan_rent_payer: Option<UncheckedAccount<'info>>,
    /// CHECK: checked against the recorded borrower.
    pub borrower: Option<UncheckedAccount<'info>>,
    /// CHECK: verified as the loan's address-only signing PDA.
    pub vault_authority: Option<UncheckedAccount<'info>>,
    /// CHECK: verified against the recorded loan and collateral token profile.
    #[account(mut)]
    pub collateral_vault: Option<UncheckedAccount<'info>>,
    pub collateral_mint: Option<Box<InterfaceAccount<'info, Mint>>>,
    pub collateral_token_program: Option<Interface<'info, TokenInterface>>,
    /// CHECK: borrower ATA validated by the handler.
    #[account(mut)]
    pub borrower_collateral_ata: Option<UncheckedAccount<'info>>,
    /// CHECK: checked against the recorded collateral vault rent payer.
    #[account(mut)]
    pub collateral_rent_payer: Option<UncheckedAccount<'info>>,
    /// CHECK: created only at funding and verified against the recorded loan and token profile.
    #[account(mut)]
    pub usdc_vault: Option<UncheckedAccount<'info>>,
    pub usdc_mint: Option<Box<InterfaceAccount<'info, Mint>>>,
    pub usdc_token_program: Option<Interface<'info, TokenInterface>>,
    /// CHECK: borrower ATA validated by the handler.
    #[account(mut)]
    pub borrower_usdc_ata: Option<UncheckedAccount<'info>>,
    /// CHECK: checked against the recorded USDC vault rent payer.
    #[account(mut)]
    pub usdc_rent_payer: Option<UncheckedAccount<'info>>,
}

pub fn handle_close_resolved(accounts: &CloseResolved) -> Result<()> {
    let request = &accounts.request;
    let Some(loan_key) = request.loan else {
        require!(
            request.status == RequestStatus::Cancelled,
            ErrorCode::InvalidState
        );
        require!(
            accounts.loan.is_none()
                && accounts.collateral_vault.is_none()
                && accounts.usdc_vault.is_none(),
            ErrorCode::InvalidAccount
        );
        return Ok(());
    };

    let (Some(loan), Some(loan_rent_payer), Some(borrower), Some(authority)) = (
        &accounts.loan,
        &accounts.loan_rent_payer,
        &accounts.borrower,
        &accounts.vault_authority,
    ) else {
        return err!(ErrorCode::InvalidAccount);
    };
    require_keys_eq!(loan.key(), loan_key, ErrorCode::InvalidAccount);
    require_keys_eq!(loan.request, request.key(), ErrorCode::InvalidAccount);
    require_keys_eq!(
        loan.market,
        accounts.market.key(),
        ErrorCode::InvalidAccount
    );
    require_keys_eq!(loan.borrower, request.borrower, ErrorCode::InvalidAccount);
    require_keys_eq!(borrower.key(), loan.borrower, ErrorCode::InvalidAccount);
    require_keys_eq!(
        loan_rent_payer.key(),
        loan.rent_payer,
        ErrorCode::InvalidAccount
    );
    check_address(loan_key, LOAN_SEED, &loan.request, loan.bump)?;
    require_keys_eq!(
        authority.key(),
        loan.vault_authority,
        ErrorCode::InvalidAccount
    );
    check_address(
        authority.key(),
        VAULT_AUTHORITY_SEED,
        &loan_key,
        loan.authority_bump,
    )?;
    require!(
        matches!(
            (request.status, loan.state),
            (RequestStatus::Cancelled, LoanState::Cancelled)
                | (
                    RequestStatus::Accepted,
                    LoanState::Refunded | LoanState::Settled
                )
        ),
        ErrorCode::InvalidState
    );
    require!(
        loan.lender_resolved
            && loan.surplus_resolved
            && loan.fee_resolved
            && loan.collateral_resolved,
        ErrorCode::OutstandingObligations
    );

    let (Some(vault), Some(mint), Some(program), Some(ata), Some(rent_payer)) = (
        &accounts.collateral_vault,
        &accounts.collateral_mint,
        &accounts.collateral_token_program,
        &accounts.borrower_collateral_ata,
        &accounts.collateral_rent_payer,
    ) else {
        return err!(ErrorCode::InvalidAccount);
    };
    let market = &accounts.market;
    require_keys_eq!(
        vault.key(),
        loan.collateral_vault,
        ErrorCode::InvalidAccount
    );
    check_address(
        vault.key(),
        COLLATERAL_VAULT_SEED,
        &loan_key,
        loan.collateral_vault_bump,
    )?;
    require_keys_eq!(
        rent_payer.key(),
        loan.collateral_vault_rent_payer,
        ErrorCode::InvalidAccount
    );
    require_keys_eq!(
        program.key(),
        market.collateral_token_program,
        ErrorCode::InvalidTokenProgram
    );
    require_keys_eq!(mint.key(), market.collateral_mint, ErrorCode::InvalidMint);
    require_eq!(
        mint.decimals,
        market.collateral_decimals,
        ErrorCode::InvalidMint
    );
    require_keys_eq!(
        *mint.to_account_info().owner,
        program.key(),
        ErrorCode::InvalidTokenProgram
    );
    let balance = check_collateral_vault(vault, &mint.key(), &authority.key())?;

    let collateral = (vault, mint, program, ata, rent_payer, balance);

    let usdc = if let Some(recorded_payer) = loan.usdc_vault_rent_payer {
        let (Some(vault), Some(mint), Some(program), Some(ata), Some(rent_payer), Some(bump)) = (
            &accounts.usdc_vault,
            &accounts.usdc_mint,
            &accounts.usdc_token_program,
            &accounts.borrower_usdc_ata,
            &accounts.usdc_rent_payer,
            loan.usdc_vault_bump,
        ) else {
            return err!(ErrorCode::InvalidAccount);
        };
        require_keys_eq!(vault.key(), loan.usdc_vault, ErrorCode::InvalidAccount);
        check_address(vault.key(), USDC_VAULT_SEED, &loan_key, bump)?;
        require_keys_eq!(rent_payer.key(), recorded_payer, ErrorCode::InvalidAccount);
        require_keys_eq!(
            program.key(),
            market.usdc_token_program,
            ErrorCode::InvalidTokenProgram
        );
        require_keys_eq!(mint.key(), market.usdc_mint, ErrorCode::InvalidMint);
        require_eq!(mint.decimals, market.usdc_decimals, ErrorCode::InvalidMint);
        require_keys_eq!(
            *mint.to_account_info().owner,
            program.key(),
            ErrorCode::InvalidTokenProgram
        );
        let balance = check_usdc_vault(vault, &mint.key(), &authority.key())?;
        Some((vault, mint, program, ata, rent_payer, balance))
    } else {
        require!(accounts.usdc_vault.is_none(), ErrorCode::InvalidAccount);
        None
    };

    let vaults = [Some(collateral), usdc];
    for (_, mint, program, ata, _, _) in vaults.into_iter().flatten() {
        require_keys_eq!(
            ata.key(),
            associated_token::get_associated_token_address_with_program_id(
                &borrower.key(),
                &mint.key(),
                &program.key(),
            ),
            ErrorCode::InvalidDestination
        );
    }

    let seeds: &[&[u8]] = &[
        VAULT_AUTHORITY_SEED,
        loan_key.as_ref(),
        &[loan.authority_bump],
    ];
    for (vault, mint, program, ata, rent_payer, balance) in vaults.into_iter().flatten() {
        accounts.sweep_vault(
            token_2022::CloseAccount {
                account: vault.to_account_info(),
                destination: rent_payer.to_account_info(),
                authority: authority.to_account_info(),
            },
            mint,
            program,
            ata,
            borrower,
            &[seeds],
            balance,
        )?;
    }
    loan.close(loan_rent_payer.to_account_info())
}

fn check_address(key: Pubkey, seed: &[u8], parent: &Pubkey, bump: u8) -> Result<()> {
    let expected = Pubkey::create_program_address(&[seed, parent.as_ref(), &[bump]], &crate::ID)
        .map_err(|_| error!(ErrorCode::InvalidAccount))?;
    require_keys_eq!(key, expected, ErrorCode::InvalidAccount);
    Ok(())
}

impl<'info> CloseResolved<'info> {
    #[allow(clippy::too_many_arguments)]
    fn sweep_vault(
        &self,
        close: token_2022::CloseAccount<'info>,
        mint: &InterfaceAccount<'info, Mint>,
        program: &Interface<'info, TokenInterface>,
        ata: &AccountInfo<'info>,
        borrower: &AccountInfo<'info>,
        signers: &[&[&[u8]]],
        balance: u64,
    ) -> Result<()> {
        if balance > 0 || !ata.data_is_empty() {
            create_ata_if_missing(
                &self.caller.to_account_info(),
                ata,
                borrower,
                &mint.to_account_info(),
                &program.to_account_info(),
                &self.system_program.to_account_info(),
                &self.associated_token_program,
            )?;
        }
        if balance > 0 {
            transfer_exact(
                program.key(),
                token_2022::TransferChecked {
                    from: close.account.clone(),
                    to: ata.clone(),
                    mint: mint.to_account_info(),
                    authority: close.authority.clone(),
                },
                signers,
                balance,
                mint.decimals,
            )?;
        }
        token_2022::close_account(CpiContext::new_with_signer(program.key(), close, signers))
    }
}
