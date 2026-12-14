use anchor_lang::prelude::*;
use anchor_lang::system_program;
use anchor_spl::{
    associated_token,
    token::{self},
    token_2022,
    token_interface::{Mint, TokenAccount as InterfaceTokenAccount, TokenInterface},
};
pub use test_swap::ACCOUNT_TYPE_ACCOUNT;
use test_swap::{has_immutable_owner, token_account_extensions_ok, BASE_TOKEN_ACCOUNT_LEN};

use crate::{
    constants::*,
    error::ErrorCode,
    financial::{
        assert_terms_match, buffered_value, eligible_limit, ltv_limit, quote_terms, raw_value,
        QuoteBounds, TermsV1,
    },
    lifecycle::RequestState,
    lifecycle::{Action, LoanLifecycle, RequestAction},
    state::*,
};

/// Create a rent-exempt PDA-owned account at a verified address.
fn create_pda_account<'info>(
    payer: &AccountInfo<'info>,
    new_account: &AccountInfo<'info>,
    system_program: &AccountInfo<'info>,
    owner: &Pubkey,
    space: usize,
    signer_seeds: &[&[u8]],
) -> Result<()> {
    let lamports = Rent::get()?.minimum_balance(space);
    let program_key = *system_program.key;
    let seeds = [signer_seeds];
    if new_account.lamports() > 0 {
        require_keys_eq!(
            *new_account.owner,
            system_program::ID,
            ErrorCode::InvalidAccount
        );
        require!(new_account.data_is_empty(), ErrorCode::InvalidAccount);
        let shortfall = lamports.saturating_sub(new_account.lamports());
        if shortfall > 0 {
            system_program::transfer(
                CpiContext::new(
                    program_key,
                    system_program::Transfer {
                        from: payer.clone(),
                        to: new_account.clone(),
                    },
                ),
                shortfall,
            )?;
        }
        system_program::allocate(
            CpiContext::new_with_signer(
                program_key,
                system_program::Allocate {
                    account_to_allocate: new_account.clone(),
                },
                &seeds,
            ),
            space as u64,
        )?;
        return system_program::assign(
            CpiContext::new_with_signer(
                program_key,
                system_program::Assign {
                    account_to_assign: new_account.clone(),
                },
                &seeds,
            ),
            owner,
        );
    }
    let cpi = CpiContext::new_with_signer(
        program_key,
        system_program::CreateAccount {
            from: payer.clone(),
            to: new_account.clone(),
        },
        &seeds,
    );
    system_program::create_account(cpi, lamports, space as u64, owner)?;
    Ok(())
}

/// Verify a Token-2022 collateral vault: canonical program, exact
/// ImmutableOwner shape, pinned mint and loan authority. Returns the balance.
///
/// Layout on current Token-2022 (account-type byte plus TLV): 165-byte base,
/// `[165]` is `AccountType::Account` (2) and `[166..170]` is the
/// zero-length ImmutableOwner entry. Verified byte-for-byte against LiteSVM
/// fixtures; any other extension or shape fails.
pub(super) fn check_collateral_vault(
    vault: &AccountInfo,
    mint: &Pubkey,
    authority: &Pubkey,
) -> Result<u64> {
    require_keys_eq!(
        *vault.owner,
        TOKEN_2022_PROGRAM,
        ErrorCode::InvalidTokenProgram
    );
    let data = vault.try_borrow_data()?;
    require!(
        has_immutable_owner(&data),
        ErrorCode::InvalidCollateralProfile
    );
    require!(
        &data[..32] == mint.as_ref(),
        ErrorCode::InvalidCollateralProfile
    );
    require!(
        &data[32..64] == authority.as_ref(),
        ErrorCode::InvalidCollateralProfile
    );
    data[64..72]
        .try_into()
        .map(u64::from_le_bytes)
        .map_err(|_| error!(ErrorCode::InvalidCollateralProfile))
}

/// Verify a classic SPL USDC vault: program, shape, mint and authority.
/// Returns the balance.
pub(super) fn check_usdc_vault(
    vault: &AccountInfo,
    mint: &Pubkey,
    authority: &Pubkey,
) -> Result<u64> {
    require_keys_eq!(
        *vault.owner,
        CLASSIC_TOKEN_PROGRAM,
        ErrorCode::InvalidTokenProgram
    );
    let data = vault.try_borrow_data()?;
    require!(data.len() == USDC_VAULT_SPACE, ErrorCode::InvalidAccount);
    require!(&data[..32] == mint.as_ref(), ErrorCode::InvalidAccount);
    require!(
        &data[32..64] == authority.as_ref(),
        ErrorCode::InvalidAccount
    );
    data[64..72]
        .try_into()
        .map(u64::from_le_bytes)
        .map_err(|_| error!(ErrorCode::InvalidAccount))
}

/// Create the canonical ATA for a recipient when absent, then verify address,
/// program owner, mint and token-account authority.
#[allow(clippy::too_many_arguments)]
pub(super) fn create_ata_if_missing<'info>(
    payer: &AccountInfo<'info>,
    ata: &AccountInfo<'info>,
    wallet: &AccountInfo<'info>,
    mint: &AccountInfo<'info>,
    token_program: &AccountInfo<'info>,
    system_program: &AccountInfo<'info>,
    ata_program: &Program<'info, associated_token::AssociatedToken>,
) -> Result<()> {
    let expected = associated_token::get_associated_token_address_with_program_id(
        &wallet.key(),
        &mint.key(),
        &token_program.key(),
    );
    require_keys_eq!(ata.key(), expected, ErrorCode::InvalidAccount);
    if ata.data_is_empty() {
        let cpi = CpiContext::new(
            ata_program.key(),
            associated_token::Create {
                payer: payer.clone(),
                associated_token: ata.clone(),
                authority: wallet.clone(),
                mint: mint.to_account_info(),
                system_program: system_program.clone(),
                token_program: token_program.clone(),
            },
        );
        associated_token::create(cpi)?;
    }
    require_keys_eq!(
        *ata.owner,
        token_program.key(),
        ErrorCode::InvalidTokenProgram
    );
    let ata_data = ata.try_borrow_data()?;
    require!(ata_data.len() >= 72, ErrorCode::InvalidAccount);
    require!(
        &ata_data[..32] == mint.key().as_ref(),
        ErrorCode::InvalidAccount
    );
    require!(
        &ata_data[32..64] == wallet.key().as_ref(),
        ErrorCode::InvalidAccount
    );
    Ok(())
}

/// Current borrowing eligibility under the live feed and configuration.
/// Never resizes: an over-limit principal fails.
fn check_current_eligibility(
    market_key: &Pubkey,
    market: &Market,
    oracle: &TestOracle,
    now: i64,
    collateral: u64,
    principal: u64,
) -> Result<()> {
    let price = current_price(market_key, market, oracle, now)?;
    let raw = raw_value(collateral, price)?;
    let buffered = buffered_value(raw, market.volatility_buffer_bps)?;
    let limit = ltv_limit(buffered, market.max_ltv_bps)?;
    let eligible = eligible_limit(limit, market.limits.max_principal);
    require!(principal <= eligible, ErrorCode::LtvExceeded);
    Ok(())
}

fn quote_bounds(limits: &InitLimitsV1) -> QuoteBounds {
    QuoteBounds {
        min_principal: limits.min_principal,
        max_principal: limits.max_principal,
        min_duration_seconds: limits.min_duration_seconds,
        max_duration_seconds: limits.max_duration_seconds,
        max_term_rate_bps: limits.max_term_rate_bps,
    }
}

pub(super) fn resume_loan(loan: &Loan) -> Result<LoanLifecycle> {
    LoanLifecycle::resume(
        loan.state.into(),
        loan.terms.duration_seconds,
        loan.funding_deadline,
        loan.draw_deadline,
        loan.drawn_at,
        loan.maturity,
    )
    .map_err(map_lifecycle_error)
}

/// IX-04: open an immutable borrow request against the current feed.
/// Allocates the expected counter value and increments it checked.
pub fn handle_create_request(
    ctx: Context<CreateRequest>,
    expected_request_id: u64,
    collateral_amount: u64,
    principal: u64,
    term_rate_bps: u16,
    duration_seconds: u64,
) -> Result<()> {
    let market = &mut ctx.accounts.market;
    require!(!market.paused, ErrorCode::MarketPaused);
    require!(
        expected_request_id == market.request_seq,
        ErrorCode::RequestIdMismatch
    );
    require!(
        collateral_amount <= market.limits.max_collateral,
        ErrorCode::InvalidAmount
    );
    let now = Clock::get()?.unix_timestamp;
    let price = current_price(&market.key(), market, &ctx.accounts.oracle, now)?;
    validate_mock_mint(
        &ctx.accounts.collateral_mint,
        TOKEN_2022_PROGRAM,
        market.mock_issuer,
    )?;
    validate_mock_mint(
        &ctx.accounts.usdc_mint,
        CLASSIC_TOKEN_PROGRAM,
        market.mock_issuer,
    )?;
    quote_terms(
        &quote_bounds(&market.limits),
        collateral_amount,
        principal,
        price,
        market.volatility_buffer_bps,
        market.max_ltv_bps,
        term_rate_bps,
        market.fee_bps,
        duration_seconds,
    )?;
    let request = &mut ctx.accounts.request;
    request.schema_version = 1;
    request.market = market.key();
    request.borrower = ctx.accounts.borrower.key();
    request.request_id = expected_request_id;
    request.collateral_amount = collateral_amount;
    request.principal = principal;
    request.term_rate_bps = term_rate_bps;
    request.duration_seconds = duration_seconds;
    request.loan = None;
    request.rent_payer = ctx.accounts.borrower.key();
    request.status = RequestStatus::Open;
    request.bump = ctx.bumps.request;
    market.request_seq = market
        .request_seq
        .checked_add(1)
        .ok_or(error!(ErrorCode::ArithmeticError))?;
    Ok(())
}

/// IX-05: borrower confirms exact TermsV1, escrows collateral, creates the
/// Accepted loan and its collateral vault. Planned USDC/receipt addresses
/// are recorded but their accounts are created at funding.
pub fn handle_accept_and_deposit(
    ctx: Context<AcceptAndDeposit>,
    expected_terms: TermsV1,
) -> Result<()> {
    let market_key = ctx.accounts.market.key();
    let request_key = ctx.accounts.request.key();
    require_keys_eq!(
        ctx.accounts.borrower.key(),
        ctx.accounts.request.borrower,
        ErrorCode::Unauthorized
    );
    require_keys_eq!(
        ctx.accounts.request.market,
        market_key,
        ErrorCode::InvalidAccount
    );
    require!(!ctx.accounts.market.paused, ErrorCode::MarketPaused);
    let next_request: RequestStatus = RequestState::from(ctx.accounts.request.status)
        .transition(RequestAction::Accept)
        .map_err(map_lifecycle_error)?
        .into();
    require!(
        ctx.accounts.request.collateral_amount <= ctx.accounts.market.limits.max_collateral,
        ErrorCode::InvalidAmount
    );
    let now = Clock::get()?.unix_timestamp;
    let price = current_price(
        &ctx.accounts.market.key(),
        &ctx.accounts.market,
        &ctx.accounts.oracle,
        now,
    )?;
    validate_mock_mint(
        &ctx.accounts.collateral_mint,
        TOKEN_2022_PROGRAM,
        ctx.accounts.market.mock_issuer,
    )?;
    {
        let source = ctx.accounts.borrower_source.to_account_info();
        require_keys_eq!(
            *source.owner,
            TOKEN_2022_PROGRAM,
            ErrorCode::InvalidTokenProgram
        );
        let data = source.try_borrow_data()?;
        require!(
            token_account_extensions_ok(&data),
            ErrorCode::InvalidCollateralProfile
        );
    }
    let recomputed = quote_terms(
        &quote_bounds(&ctx.accounts.market.limits),
        ctx.accounts.request.collateral_amount,
        ctx.accounts.request.principal,
        price,
        ctx.accounts.market.volatility_buffer_bps,
        ctx.accounts.market.max_ltv_bps,
        ctx.accounts.request.term_rate_bps,
        ctx.accounts.market.fee_bps,
        ctx.accounts.request.duration_seconds,
    )?;
    assert_terms_match(&expected_terms, &recomputed)?;

    let (loan_key, loan_bump) =
        Pubkey::find_program_address(&[LOAN_SEED, request_key.as_ref()], &crate::ID);
    require_keys_eq!(ctx.accounts.loan.key(), loan_key, ErrorCode::InvalidAccount);
    require!(ctx.accounts.loan.data_is_empty(), ErrorCode::InvalidState);
    let loan_space = 8 + Loan::INIT_SPACE;
    let loan_seeds: &[&[u8]] = &[LOAN_SEED, request_key.as_ref(), &[loan_bump]];
    create_pda_account(
        &ctx.accounts.borrower.to_account_info(),
        &ctx.accounts.loan.to_account_info(),
        &ctx.accounts.system_program.to_account_info(),
        &crate::ID,
        loan_space,
        loan_seeds,
    )?;
    // Anchor's derived `try_serialize` writes the discriminator itself.
    {
        let rent = Rent::get()?;
        let loan_info = ctx.accounts.loan.to_account_info();
        msg!(
            "loan rent check: lamports={} len={} minimum={}",
            loan_info.lamports(),
            loan_info.try_data_len()?,
            rent.minimum_balance(loan_space)
        );
        require!(
            rent.is_exempt(loan_info.lamports(), loan_info.try_data_len()?),
            ErrorCode::InvalidAccount
        );
    }
    let (vault_key, vault_bump) =
        Pubkey::find_program_address(&[COLLATERAL_VAULT_SEED, loan_key.as_ref()], &crate::ID);
    require_keys_eq!(
        ctx.accounts.collateral_vault.key(),
        vault_key,
        ErrorCode::InvalidAccount
    );
    let (authority_key, authority_bump) =
        Pubkey::find_program_address(&[VAULT_AUTHORITY_SEED, loan_key.as_ref()], &crate::ID);
    require_keys_eq!(
        ctx.accounts.vault_authority.key(),
        authority_key,
        ErrorCode::InvalidAccount
    );
    create_pda_account(
        &ctx.accounts.borrower.to_account_info(),
        &ctx.accounts.collateral_vault.to_account_info(),
        &ctx.accounts.system_program.to_account_info(),
        &TOKEN_2022_PROGRAM,
        COLLATERAL_VAULT_SPACE,
        &[COLLATERAL_VAULT_SEED, loan_key.as_ref(), &[vault_bump]],
    )?;
    let immutable_owner_cpi = CpiContext::new(
        TOKEN_2022_PROGRAM,
        token_2022::InitializeImmutableOwner {
            account: ctx.accounts.collateral_vault.to_account_info(),
        },
    );
    token_2022::initialize_immutable_owner(immutable_owner_cpi)?;
    let init_vault_cpi = CpiContext::new(
        TOKEN_2022_PROGRAM,
        token_2022::InitializeAccount3 {
            account: ctx.accounts.collateral_vault.to_account_info(),
            mint: ctx.accounts.collateral_mint.to_account_info(),
            authority: ctx.accounts.vault_authority.to_account_info(),
        },
    );
    token_2022::initialize_account3(init_vault_cpi)?;
    let source_before = ctx.accounts.borrower_source.amount;
    let transfer_cpi = CpiContext::new(
        TOKEN_2022_PROGRAM,
        token_2022::TransferChecked {
            from: ctx.accounts.borrower_source.to_account_info(),
            mint: ctx.accounts.collateral_mint.to_account_info(),
            to: ctx.accounts.collateral_vault.to_account_info(),
            authority: ctx.accounts.borrower.to_account_info(),
        },
    );
    token_2022::transfer_checked(
        transfer_cpi,
        expected_terms.collateral_amount,
        ctx.accounts.collateral_mint.decimals,
    )?;
    ctx.accounts.borrower_source.reload()?;
    require!(
        source_before
            .checked_sub(ctx.accounts.borrower_source.amount)
            .ok_or(error!(ErrorCode::ArithmeticError))?
            == expected_terms.collateral_amount,
        ErrorCode::InvalidCollateralProfile
    );
    let vault_balance = check_collateral_vault(
        &ctx.accounts.collateral_vault.to_account_info(),
        &ctx.accounts.collateral_mint.key(),
        &authority_key,
    )?;
    require!(
        vault_balance == expected_terms.collateral_amount,
        ErrorCode::InvalidCollateralProfile
    );

    let (usdc_vault_key, usdc_vault_bump) =
        Pubkey::find_program_address(&[USDC_VAULT_SEED, loan_key.as_ref()], &crate::ID);
    let (_planned_receipt, receipt_bump) =
        Pubkey::find_program_address(&[RECEIPT_SEED, loan_key.as_ref()], &crate::ID);
    let funding_deadline = now
        .checked_add(ctx.accounts.market.funding_window_seconds as i64)
        .ok_or(error!(ErrorCode::ArithmeticError))?;
    let loan = Loan {
        schema_version: 1,
        market: market_key,
        request: request_key,
        borrower: ctx.accounts.borrower.key(),
        original_lender: None,
        terms: expected_terms,
        collateral_vault: vault_key,
        usdc_vault: usdc_vault_key,
        vault_authority: authority_key,
        receipt_mint: None,
        rent_payer: ctx.accounts.borrower.key(),
        collateral_vault_rent_payer: ctx.accounts.borrower.key(),
        usdc_vault_rent_payer: None,
        accepted_at: now,
        funding_deadline,
        funded_at: None,
        drawn_at: None,
        maturity: None,
        draw_deadline: None,
        state: LoanState::Accepted,
        lender_entitlement: 0,
        lender_resolved: true,
        surplus: 0,
        surplus_resolved: true,
        fee_paid: 0,
        fee_resolved: true,
        collateral_resolved: false,
        principal_loss: 0,
        interest_loss: 0,
        sale_proceeds: 0,
        bump: loan_bump,
        authority_bump,
        collateral_vault_bump: vault_bump,
        usdc_vault_bump: Some(usdc_vault_bump),
        receipt_mint_bump: Some(receipt_bump),
    };
    loan.try_serialize(&mut &mut ctx.accounts.loan.try_borrow_mut_data()?[..])?;
    let request = &mut ctx.accounts.request;
    request.status = next_request;
    request.loan = Some(loan_key);
    Ok(())
}

/// IX-08: lender funds an Accepted loan before its deadline. Compares the
/// stored terms exactly, rechecks current LTV/profile without repricing,
/// creates the USDC vault and one-receipt mint (authority revoked), and
/// records the original lender. Principal transfer and receipt issuance
/// are atomic.
#[allow(clippy::too_many_arguments)]
pub fn handle_fund_loan(ctx: Context<FundLoan>, expected_terms: TermsV1) -> Result<()> {
    let market_key = ctx.accounts.market.key();
    let market = &ctx.accounts.market;
    let request_key = ctx.accounts.request.key();
    let loan_key = ctx.accounts.loan.key();
    require!(!market.paused, ErrorCode::MarketPaused);
    require_keys_eq!(
        ctx.accounts.request.market,
        market_key,
        ErrorCode::InvalidAccount
    );
    require!(
        ctx.accounts.request.status == RequestStatus::Accepted,
        ErrorCode::InvalidState
    );
    require_keys_eq!(
        ctx.accounts.loan.request,
        request_key,
        ErrorCode::InvalidAccount
    );
    require_keys_eq!(
        ctx.accounts.loan.market,
        market_key,
        ErrorCode::InvalidAccount
    );
    assert_terms_match(&expected_terms, &ctx.accounts.loan.terms)?;
    let now = Clock::get()?.unix_timestamp;
    let lifecycle = resume_loan(&ctx.accounts.loan)?;
    lifecycle
        .transition(Action::Fund, now)
        .map_err(map_lifecycle_error)?;
    check_current_eligibility(
        &market_key,
        market,
        &ctx.accounts.oracle,
        now,
        ctx.accounts.loan.terms.collateral_amount,
        ctx.accounts.loan.terms.principal,
    )?;
    validate_mock_mint(
        &ctx.accounts.collateral_mint,
        TOKEN_2022_PROGRAM,
        market.mock_issuer,
    )?;
    validate_mock_mint(
        &ctx.accounts.usdc_mint,
        CLASSIC_TOKEN_PROGRAM,
        market.mock_issuer,
    )?;
    let vault_balance = check_collateral_vault(
        &ctx.accounts.collateral_vault.to_account_info(),
        &ctx.accounts.collateral_mint.key(),
        &ctx.accounts.loan.vault_authority,
    )?;
    require!(
        vault_balance >= ctx.accounts.loan.terms.collateral_amount,
        ErrorCode::CollateralNotSecured
    );
    let (vault_key, _) =
        Pubkey::find_program_address(&[VAULT_AUTHORITY_SEED, loan_key.as_ref()], &crate::ID);
    require_keys_eq!(
        ctx.accounts.vault_authority.key(),
        vault_key,
        ErrorCode::InvalidAccount
    );
    let (usdc_vault_key, usdc_vault_bump) =
        Pubkey::find_program_address(&[USDC_VAULT_SEED, loan_key.as_ref()], &crate::ID);
    require_keys_eq!(
        ctx.accounts.usdc_vault.key(),
        usdc_vault_key,
        ErrorCode::InvalidAccount
    );
    let (receipt_key, _) =
        Pubkey::find_program_address(&[RECEIPT_SEED, loan_key.as_ref()], &crate::ID);
    require_keys_eq!(
        ctx.accounts.receipt_mint.key(),
        receipt_key,
        ErrorCode::InvalidAccount
    );

    let lender_key = ctx.accounts.lender.key();
    let vault_seeds: &[&[u8]] = &[USDC_VAULT_SEED, loan_key.as_ref(), &[usdc_vault_bump]];
    create_pda_account(
        &ctx.accounts.lender.to_account_info(),
        &ctx.accounts.usdc_vault.to_account_info(),
        &ctx.accounts.system_program.to_account_info(),
        &CLASSIC_TOKEN_PROGRAM,
        BASE_TOKEN_ACCOUNT_LEN,
        vault_seeds,
    )?;
    token::initialize_account(CpiContext::new(
        CLASSIC_TOKEN_PROGRAM,
        token::InitializeAccount {
            account: ctx.accounts.usdc_vault.to_account_info(),
            mint: ctx.accounts.usdc_mint.to_account_info(),
            authority: ctx.accounts.vault_authority.to_account_info(),
            rent: ctx.accounts.rent.to_account_info(),
        },
    ))?;
    let source_before = ctx.accounts.lender_source.amount;
    let transfer_cpi = CpiContext::new(
        CLASSIC_TOKEN_PROGRAM,
        token::TransferChecked {
            from: ctx.accounts.lender_source.to_account_info(),
            mint: ctx.accounts.usdc_mint.to_account_info(),
            to: ctx.accounts.usdc_vault.to_account_info(),
            authority: ctx.accounts.lender.to_account_info(),
        },
    );
    token::transfer_checked(
        transfer_cpi,
        ctx.accounts.loan.terms.principal,
        ctx.accounts.usdc_mint.decimals,
    )?;
    ctx.accounts.lender_source.reload()?;
    require!(
        source_before
            .checked_sub(ctx.accounts.lender_source.amount)
            .ok_or(error!(ErrorCode::ArithmeticError))?
            == ctx.accounts.loan.terms.principal,
        ErrorCode::InvalidAmount
    );
    let debt = check_usdc_vault(
        &ctx.accounts.usdc_vault.to_account_info(),
        &ctx.accounts.usdc_mint.key(),
        &ctx.accounts.loan.vault_authority,
    )?;
    require!(
        debt == ctx.accounts.loan.terms.principal,
        ErrorCode::InvalidAmount
    );
    let receipt_signer_seeds: &[&[u8]] = &[
        RECEIPT_SEED,
        loan_key.as_ref(),
        &[ctx
            .accounts
            .loan
            .receipt_mint_bump
            .ok_or(error!(ErrorCode::InvalidAccount))?],
    ];
    create_pda_account(
        &ctx.accounts.lender.to_account_info(),
        &ctx.accounts.receipt_mint.to_account_info(),
        &ctx.accounts.system_program.to_account_info(),
        &CLASSIC_TOKEN_PROGRAM,
        RECEIPT_MINT_SPACE,
        receipt_signer_seeds,
    )?;
    let init_receipt_cpi = CpiContext::new(
        CLASSIC_TOKEN_PROGRAM,
        token::InitializeMint {
            mint: ctx.accounts.receipt_mint.to_account_info(),
            rent: ctx.accounts.rent.to_account_info(),
        },
    );
    token::initialize_mint(
        init_receipt_cpi,
        0,
        &ctx.accounts.vault_authority.key(),
        None,
    )?;
    let receipt_mint_info = ctx.accounts.receipt_mint.to_account_info();
    create_ata_if_missing(
        &ctx.accounts.lender.to_account_info(),
        &ctx.accounts.lender_receipt_ata.to_account_info(),
        &ctx.accounts.lender.to_account_info(),
        &receipt_mint_info,
        &ctx.accounts.token_program.to_account_info(),
        &ctx.accounts.system_program.to_account_info(),
        &ctx.accounts.associated_token_program,
    )?;
    let authority_signer_seeds: &[&[u8]] = &[
        VAULT_AUTHORITY_SEED,
        loan_key.as_ref(),
        &[ctx.accounts.loan.authority_bump],
    ];
    let authority_seeds = [authority_signer_seeds];
    let mint_to_cpi = CpiContext::new_with_signer(
        CLASSIC_TOKEN_PROGRAM,
        token::MintTo {
            mint: ctx.accounts.receipt_mint.to_account_info(),
            to: ctx.accounts.lender_receipt_ata.to_account_info(),
            authority: ctx.accounts.vault_authority.to_account_info(),
        },
        &authority_seeds,
    );
    token::mint_to(mint_to_cpi, 1)?;
    {
        let mint_data = ctx.accounts.receipt_mint.try_borrow_data()?;
        let supply = u64::from_le_bytes(
            mint_data[36..44]
                .try_into()
                .map_err(|_| error!(ErrorCode::InvalidAccount))?,
        );
        require!(supply == 1, ErrorCode::InvalidAmount);
    }
    let revoke_cpi = CpiContext::new_with_signer(
        CLASSIC_TOKEN_PROGRAM,
        token::SetAuthority {
            current_authority: ctx.accounts.vault_authority.to_account_info(),
            account_or_mint: ctx.accounts.receipt_mint.to_account_info(),
        },
        &authority_seeds,
    );
    token::set_authority(
        revoke_cpi,
        anchor_spl::token::spl_token::instruction::AuthorityType::MintTokens,
        None,
    )?;
    {
        let mint_data = ctx.accounts.receipt_mint.try_borrow_data()?;
        require!(mint_data[..4] == [0; 4], ErrorCode::InvalidAccount);
    }
    let ata_amount = {
        let ata_data = ctx.accounts.lender_receipt_ata.try_borrow_data()?;
        u64::from_le_bytes(
            ata_data[64..72]
                .try_into()
                .map_err(|_| error!(ErrorCode::InvalidAccount))?,
        )
    };
    require!(ata_amount == 1, ErrorCode::InvalidAmount);

    let draw_deadline = now
        .checked_add(market.drawdown_window_seconds as i64)
        .ok_or(error!(ErrorCode::ArithmeticError))?;
    let loan = &mut ctx.accounts.loan;
    loan.original_lender = Some(lender_key);
    loan.receipt_mint = Some(receipt_key);
    loan.usdc_vault_rent_payer = Some(lender_key);
    loan.funded_at = Some(now);
    loan.draw_deadline = Some(draw_deadline);
    loan.state = LoanState::Funded;
    Ok(())
}

/// IX-09: recorded borrower draws the funded principal before its deadline.
/// Checks fresh oracle, secured collateral and the original profile; no LTV
/// gate and no repricing. Allowed while paused.
pub fn handle_draw_down(ctx: Context<DrawDown>, expected_terms: TermsV1) -> Result<()> {
    let market_key = ctx.accounts.market.key();
    require_keys_eq!(
        ctx.accounts.borrower.key(),
        ctx.accounts.loan.borrower,
        ErrorCode::Unauthorized
    );
    require_keys_eq!(
        ctx.accounts.loan.market,
        market_key,
        ErrorCode::InvalidAccount
    );
    assert_terms_match(&expected_terms, &ctx.accounts.loan.terms)?;
    let now = Clock::get()?.unix_timestamp;
    let lifecycle = resume_loan(&ctx.accounts.loan)?;
    lifecycle
        .transition(Action::DrawDown, now)
        .map_err(map_lifecycle_error)?;
    current_price(&market_key, &ctx.accounts.market, &ctx.accounts.oracle, now)?;
    validate_mock_mint(
        &ctx.accounts.collateral_mint,
        TOKEN_2022_PROGRAM,
        ctx.accounts.market.mock_issuer,
    )?;
    validate_mock_mint(
        &ctx.accounts.usdc_mint,
        CLASSIC_TOKEN_PROGRAM,
        ctx.accounts.market.mock_issuer,
    )?;
    let secured = check_collateral_vault(
        &ctx.accounts.collateral_vault.to_account_info(),
        &ctx.accounts.collateral_mint.key(),
        &ctx.accounts.loan.vault_authority,
    )?;
    require!(
        secured >= ctx.accounts.loan.terms.collateral_amount,
        ErrorCode::CollateralNotSecured
    );
    let loan_key = ctx.accounts.loan.key();
    let (vault_key, _) =
        Pubkey::find_program_address(&[VAULT_AUTHORITY_SEED, loan_key.as_ref()], &crate::ID);
    require_keys_eq!(
        ctx.accounts.vault_authority.key(),
        vault_key,
        ErrorCode::InvalidAccount
    );
    create_ata_if_missing(
        &ctx.accounts.borrower.to_account_info(),
        &ctx.accounts.borrower_usdc_ata.to_account_info(),
        &ctx.accounts.borrower.to_account_info(),
        &ctx.accounts.usdc_mint.to_account_info(),
        &ctx.accounts.usdc_token_program.to_account_info(),
        &ctx.accounts.system_program.to_account_info(),
        &ctx.accounts.associated_token_program,
    )?;
    let recipient = ctx.accounts.borrower_usdc_ata.to_account_info();
    let destination_before = check_usdc_vault(
        &recipient,
        &ctx.accounts.usdc_mint.key(),
        &ctx.accounts.borrower.key(),
    )?;
    let principal = ctx.accounts.loan.terms.principal;
    let loan_key = ctx.accounts.loan.key();
    let authority_bump = ctx.accounts.loan.authority_bump;
    let vault_before = check_usdc_vault(
        &ctx.accounts.usdc_vault.to_account_info(),
        &ctx.accounts.usdc_mint.key(),
        &ctx.accounts.loan.vault_authority,
    )?;
    let authority_seeds: &[&[u8]] = &[VAULT_AUTHORITY_SEED, loan_key.as_ref(), &[authority_bump]];
    let authority_seed_wrap = [authority_seeds];
    let transfer_cpi = CpiContext::new_with_signer(
        CLASSIC_TOKEN_PROGRAM,
        token::TransferChecked {
            from: ctx.accounts.usdc_vault.to_account_info(),
            mint: ctx.accounts.usdc_mint.to_account_info(),
            to: ctx.accounts.borrower_usdc_ata.to_account_info(),
            authority: ctx.accounts.vault_authority.to_account_info(),
        },
        &authority_seed_wrap,
    );
    token::transfer_checked(transfer_cpi, principal, ctx.accounts.usdc_mint.decimals)?;
    let vault_after = check_usdc_vault(
        &ctx.accounts.usdc_vault.to_account_info(),
        &ctx.accounts.usdc_mint.key(),
        &ctx.accounts.loan.vault_authority,
    )?;
    require!(
        vault_before
            .checked_sub(vault_after)
            .ok_or(error!(ErrorCode::ArithmeticError))?
            == principal,
        ErrorCode::InvalidAmount
    );
    let destination_after = check_usdc_vault(
        &recipient,
        &ctx.accounts.usdc_mint.key(),
        &ctx.accounts.borrower.key(),
    )?;
    require!(
        destination_after.checked_sub(destination_before) == Some(principal),
        ErrorCode::InvalidAmount
    );
    let loan = &mut ctx.accounts.loan;
    loan.drawn_at = Some(now);
    loan.maturity = Some(
        now.checked_add(loan.terms.duration_seconds as i64)
            .ok_or(error!(ErrorCode::ArithmeticError))?,
    );
    loan.state = LoanState::Active;
    Ok(())
}

/// IX-07: cancel an Open draft without movement, or an Accepted unfunded loan
/// with exact collateral return. Never a funded loan.
pub fn handle_close_request(ctx: Context<CloseRequest>) -> Result<()> {
    require_keys_eq!(
        ctx.accounts.borrower.key(),
        ctx.accounts.request.borrower,
        ErrorCode::Unauthorized
    );
    require_keys_eq!(
        ctx.accounts.request.market,
        ctx.accounts.market.key(),
        ErrorCode::InvalidAccount
    );
    let next_request: RequestStatus = RequestState::from(ctx.accounts.request.status)
        .transition(RequestAction::Cancel)
        .map_err(map_lifecycle_error)?
        .into();
    match ctx.accounts.request.loan {
        None => {
            require!(ctx.accounts.loan.is_none(), ErrorCode::InvalidState);
            ctx.accounts.request.status = next_request;
            Ok(())
        }
        Some(loan_key) => {
            let mint = ctx
                .accounts
                .collateral_mint
                .as_ref()
                .ok_or(error!(ErrorCode::InvalidAccount))?;
            let token_program = ctx
                .accounts
                .token_program
                .as_ref()
                .ok_or(error!(ErrorCode::InvalidAccount))?;
            require_keys_eq!(
                mint.key(),
                ctx.accounts.market.collateral_mint,
                ErrorCode::InvalidMint
            );
            require_keys_eq!(
                token_program.key(),
                ctx.accounts.market.collateral_token_program,
                ErrorCode::InvalidTokenProgram
            );
            let vault = ctx
                .accounts
                .collateral_vault
                .as_ref()
                .ok_or(error!(ErrorCode::InvalidAccount))?;
            let authority = ctx
                .accounts
                .vault_authority
                .as_ref()
                .ok_or(error!(ErrorCode::InvalidAccount))?;
            let ata = ctx
                .accounts
                .borrower_collateral_ata
                .as_ref()
                .ok_or(error!(ErrorCode::InvalidAccount))?;
            let loan = ctx
                .accounts
                .loan
                .as_mut()
                .ok_or(error!(ErrorCode::InvalidAccount))?;
            require_keys_eq!(loan.key(), loan_key, ErrorCode::InvalidAccount);
            require_keys_eq!(
                loan.request,
                ctx.accounts.request.key(),
                ErrorCode::InvalidAccount
            );
            require!(loan.state == LoanState::Accepted, ErrorCode::InvalidState);
            require_keys_eq!(
                loan.collateral_vault,
                vault.key(),
                ErrorCode::InvalidAccount
            );
            require_keys_eq!(
                loan.vault_authority,
                authority.key(),
                ErrorCode::InvalidAccount
            );
            let quantity = loan.terms.collateral_amount;
            let vault_balance = check_collateral_vault(
                &vault.to_account_info(),
                &mint.key(),
                &loan.vault_authority,
            )?;
            require!(vault_balance >= quantity, ErrorCode::CollateralNotSecured);
            let ata_before = if ata.data_len() < 72 {
                0
            } else {
                let ata_data = ata.try_borrow_data()?;
                u64::from_le_bytes(
                    ata_data[64..72]
                        .try_into()
                        .map_err(|_| error!(ErrorCode::InvalidAccount))?,
                )
            };
            create_ata_if_missing(
                &ctx.accounts.borrower.to_account_info(),
                &ata.to_account_info(),
                &ctx.accounts.borrower.to_account_info(),
                &mint.to_account_info(),
                &token_program.to_account_info(),
                &ctx.accounts.system_program.to_account_info(),
                &ctx.accounts.associated_token_program,
            )?;
            let authority_seeds: &[&[u8]] = &[
                VAULT_AUTHORITY_SEED,
                loan_key.as_ref(),
                &[loan.authority_bump],
            ];
            let authority_seed_wrap = [authority_seeds];
            let transfer_cpi = CpiContext::new_with_signer(
                TOKEN_2022_PROGRAM,
                token_2022::TransferChecked {
                    from: vault.to_account_info(),
                    mint: mint.to_account_info(),
                    to: ata.to_account_info(),
                    authority: authority.to_account_info(),
                },
                &authority_seed_wrap,
            );
            token_2022::transfer_checked(transfer_cpi, quantity, mint.decimals)?;
            let vault_after = check_collateral_vault(
                &vault.to_account_info(),
                &mint.key(),
                &loan.vault_authority,
            )?;
            require!(
                vault_balance
                    .checked_sub(vault_after)
                    .ok_or(error!(ErrorCode::ArithmeticError))?
                    == quantity,
                ErrorCode::InvalidCollateralProfile
            );
            let ata_data = ata.try_borrow_data()?;
            require!(ata_data.len() >= 72, ErrorCode::InvalidAccount);
            let ata_after = u64::from_le_bytes(
                ata_data[64..72]
                    .try_into()
                    .map_err(|_| error!(ErrorCode::InvalidAccount))?,
            );
            drop(ata_data);
            require!(
                ata_after
                    .checked_sub(ata_before)
                    .ok_or(error!(ErrorCode::ArithmeticError))?
                    == quantity,
                ErrorCode::InvalidCollateralProfile
            );
            loan.state = LoanState::Cancelled;
            loan.collateral_resolved = true;
            ctx.accounts.request.status = next_request;
            Ok(())
        }
    }
}

#[derive(Accounts)]
#[instruction(expected_request_id: u64)]
pub struct CreateRequest<'info> {
    #[account(mut)]
    pub borrower: Signer<'info>,
    #[account(
        mut,
        seeds = [MARKET_SEED, &market.market_id.to_le_bytes()],
        bump = market.bump,
        constraint = market.schema_version == MARKET_SCHEMA_VERSION @ ErrorCode::InvalidAccount
    )]
    pub market: Account<'info, Market>,
    #[account(
        address = market.oracle @ ErrorCode::OracleUnavailable,
        seeds = [ORACLE_SEED, market.key().as_ref()],
        bump = oracle.bump,
        constraint = oracle.schema_version == ORACLE_SCHEMA_VERSION @ ErrorCode::OracleUnavailable,
        constraint = oracle.publisher == market.oracle_publisher @ ErrorCode::OracleUnavailable
    )]
    pub oracle: Account<'info, TestOracle>,
    #[account(
        init,
        payer = borrower,
        space = 8 + LoanRequest::INIT_SPACE,
        seeds = [REQUEST_SEED, market.key().as_ref(), &expected_request_id.to_le_bytes()],
        bump
    )]
    pub request: Account<'info, LoanRequest>,
    #[account(address = market.collateral_mint @ ErrorCode::InvalidMint)]
    pub collateral_mint: InterfaceAccount<'info, Mint>,
    #[account(address = market.usdc_mint @ ErrorCode::InvalidMint)]
    pub usdc_mint: InterfaceAccount<'info, Mint>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct AcceptAndDeposit<'info> {
    #[account(mut)]
    pub borrower: Signer<'info>,
    #[account(
        seeds = [MARKET_SEED, &market.market_id.to_le_bytes()],
        bump = market.bump,
        constraint = market.schema_version == MARKET_SCHEMA_VERSION @ ErrorCode::InvalidAccount
    )]
    pub market: Account<'info, Market>,
    #[account(
        address = market.oracle @ ErrorCode::OracleUnavailable,
        seeds = [ORACLE_SEED, market.key().as_ref()],
        bump = oracle.bump,
        constraint = oracle.schema_version == ORACLE_SCHEMA_VERSION @ ErrorCode::OracleUnavailable,
        constraint = oracle.publisher == market.oracle_publisher @ ErrorCode::OracleUnavailable
    )]
    pub oracle: Account<'info, TestOracle>,
    #[account(
        mut,
        seeds = [REQUEST_SEED, market.key().as_ref(), &request.request_id.to_le_bytes()],
        bump = request.bump,
        constraint = request.schema_version == 1 @ ErrorCode::InvalidAccount
    )]
    pub request: Account<'info, LoanRequest>,
    /// CHECK: created by this handler; address verified against the loan
    /// derivation before creation. Owner, discriminator and rent exemption
    /// are verified explicitly below.
    #[account(mut)]
    pub loan: UncheckedAccount<'info>,
    /// CHECK: created by this handler as a Token-2022 account with
    /// ImmutableOwner; address verified against the loan derivation.
    #[account(mut)]
    pub collateral_vault: UncheckedAccount<'info>,
    /// CHECK: address-only PDA signer; verified against the loan derivation.
    pub vault_authority: UncheckedAccount<'info>,
    #[account(
        mut,
        token::mint = collateral_mint,
        token::authority = borrower
    )]
    pub borrower_source: InterfaceAccount<'info, InterfaceTokenAccount>,
    #[account(address = market.collateral_mint @ ErrorCode::InvalidMint)]
    pub collateral_mint: InterfaceAccount<'info, Mint>,
    #[account(address = TOKEN_2022_PROGRAM @ ErrorCode::InvalidTokenProgram)]
    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct CloseRequest<'info> {
    #[account(mut)]
    pub borrower: Signer<'info>,
    #[account(
        seeds = [MARKET_SEED, &market.market_id.to_le_bytes()],
        bump = market.bump,
        constraint = market.schema_version == MARKET_SCHEMA_VERSION @ ErrorCode::InvalidAccount
    )]
    pub market: Account<'info, Market>,
    #[account(
        mut,
        seeds = [REQUEST_SEED, market.key().as_ref(), &request.request_id.to_le_bytes()],
        bump = request.bump,
        constraint = request.schema_version == 1 @ ErrorCode::InvalidAccount
    )]
    pub request: Account<'info, LoanRequest>,
    pub system_program: Program<'info, System>,
    pub associated_token_program: Program<'info, associated_token::AssociatedToken>,
    /// Accepted branch only: the resolved loan. Must be absent for drafts.
    /// Optional accounts trail so drafts can omit them.
    #[account(mut,
        constraint = loan.schema_version == 1 @ ErrorCode::InvalidAccount
    )]
    pub loan: Option<Account<'info, Loan>>,
    /// CHECK: accepted branch only; verified against the stored loan.
    #[account(mut)]
    pub collateral_vault: Option<UncheckedAccount<'info>>,
    /// CHECK: accepted branch only; verified against the stored loan.
    pub vault_authority: Option<UncheckedAccount<'info>>,
    pub collateral_mint: Option<InterfaceAccount<'info, Mint>>,
    pub token_program: Option<Interface<'info, TokenInterface>>,
    /// CHECK: accepted branch only; canonical borrower ATA, created if missing.
    #[account(mut)]
    pub borrower_collateral_ata: Option<UncheckedAccount<'info>>,
}

#[derive(Accounts)]
pub struct FundLoan<'info> {
    #[account(mut)]
    pub lender: Signer<'info>,
    #[account(
        seeds = [MARKET_SEED, &market.market_id.to_le_bytes()],
        bump = market.bump,
        constraint = market.schema_version == MARKET_SCHEMA_VERSION @ ErrorCode::InvalidAccount
    )]
    pub market: Box<Account<'info, Market>>,
    #[account(
        address = market.oracle @ ErrorCode::OracleUnavailable,
        seeds = [ORACLE_SEED, market.key().as_ref()],
        bump = oracle.bump,
        constraint = oracle.schema_version == ORACLE_SCHEMA_VERSION @ ErrorCode::OracleUnavailable,
        constraint = oracle.publisher == market.oracle_publisher @ ErrorCode::OracleUnavailable
    )]
    pub oracle: Box<Account<'info, TestOracle>>,
    #[account(
        seeds = [REQUEST_SEED, market.key().as_ref(), &request.request_id.to_le_bytes()],
        bump = request.bump,
        constraint = request.schema_version == 1 @ ErrorCode::InvalidAccount
    )]
    pub request: Box<Account<'info, LoanRequest>>,
    #[account(
        mut,
        seeds = [LOAN_SEED, request.key().as_ref()],
        bump = loan.bump,
        constraint = loan.schema_version == 1 @ ErrorCode::InvalidAccount
    )]
    pub loan: Box<Account<'info, Loan>>,
    /// CHECK: custody verified by the handler (program, shape, mint, authority).
    #[account(address = loan.collateral_vault @ ErrorCode::InvalidAccount)]
    pub collateral_vault: UncheckedAccount<'info>,
    #[account(address = market.collateral_mint @ ErrorCode::InvalidMint)]
    pub collateral_mint: InterfaceAccount<'info, Mint>,
    /// CHECK: initialized after validating the accepted loan and canonical PDA.
    #[account(mut)]
    pub usdc_vault: UncheckedAccount<'info>,
    #[account(mut, token::mint = usdc_mint, token::authority = lender)]
    pub lender_source: InterfaceAccount<'info, InterfaceTokenAccount>,
    #[account(address = market.usdc_mint @ ErrorCode::InvalidMint)]
    pub usdc_mint: InterfaceAccount<'info, Mint>,
    #[account(address = CLASSIC_TOKEN_PROGRAM @ ErrorCode::InvalidTokenProgram)]
    pub token_program: Interface<'info, TokenInterface>,
    /// CHECK: receipt mint created by this handler; address verified against
    /// the loan derivation before creation.
    #[account(mut)]
    pub receipt_mint: UncheckedAccount<'info>,
    /// CHECK: canonical lender ATA for the receipt mint, created if missing.
    #[account(mut)]
    pub lender_receipt_ata: UncheckedAccount<'info>,
    /// CHECK: address-only PDA signer; verified against the loan derivation.
    pub vault_authority: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
    pub associated_token_program: Program<'info, associated_token::AssociatedToken>,
    pub rent: Sysvar<'info, Rent>,
}

#[derive(Accounts)]
pub struct DrawDown<'info> {
    #[account(mut)]
    pub borrower: Signer<'info>,
    #[account(
        seeds = [MARKET_SEED, &market.market_id.to_le_bytes()],
        bump = market.bump,
        constraint = market.schema_version == MARKET_SCHEMA_VERSION @ ErrorCode::InvalidAccount
    )]
    pub market: Box<Account<'info, Market>>,
    #[account(
        address = market.oracle @ ErrorCode::OracleUnavailable,
        seeds = [ORACLE_SEED, market.key().as_ref()],
        bump = oracle.bump,
        constraint = oracle.schema_version == ORACLE_SCHEMA_VERSION @ ErrorCode::OracleUnavailable,
        constraint = oracle.publisher == market.oracle_publisher @ ErrorCode::OracleUnavailable
    )]
    pub oracle: Box<Account<'info, TestOracle>>,
    #[account(
        mut,
        seeds = [LOAN_SEED, loan.request.as_ref()],
        bump = loan.bump,
        constraint = loan.schema_version == 1 @ ErrorCode::InvalidAccount
    )]
    pub loan: Box<Account<'info, Loan>>,
    /// CHECK: custody verified by the handler (program, shape, mint, authority).
    #[account(address = loan.collateral_vault @ ErrorCode::InvalidAccount)]
    pub collateral_vault: UncheckedAccount<'info>,
    /// CHECK: address and token custody validated before transfer.
    #[account(mut, address = loan.usdc_vault @ ErrorCode::InvalidAccount)]
    pub usdc_vault: UncheckedAccount<'info>,
    #[account(address = market.collateral_mint @ ErrorCode::InvalidMint)]
    pub collateral_mint: InterfaceAccount<'info, Mint>,
    #[account(address = market.usdc_mint @ ErrorCode::InvalidMint)]
    pub usdc_mint: InterfaceAccount<'info, Mint>,
    #[account(address = TOKEN_2022_PROGRAM @ ErrorCode::InvalidTokenProgram)]
    pub collateral_token_program: Interface<'info, TokenInterface>,
    #[account(address = CLASSIC_TOKEN_PROGRAM @ ErrorCode::InvalidTokenProgram)]
    pub usdc_token_program: Interface<'info, TokenInterface>,
    /// CHECK: address-only PDA signer; verified against the loan derivation.
    pub vault_authority: UncheckedAccount<'info>,
    /// CHECK: canonical borrower USDC ATA, created if missing.
    #[account(mut)]
    pub borrower_usdc_ata: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
    pub associated_token_program: Program<'info, associated_token::AssociatedToken>,
}

pub fn handle_refund_expired(accounts: &mut RefundExpired) -> Result<()> {
    let custody = &mut accounts.custody;
    let loan = &custody.loan;
    let actor = custody.actor.key();
    require!(
        loan.borrower == actor || loan.original_lender == Some(actor),
        ErrorCode::Unauthorized
    );
    let next = resume_loan(loan)?
        .transition(Action::Refund, Clock::get()?.unix_timestamp)
        .map_err(map_lifecycle_error)?;

    custody.pay_usdc(
        &accounts.lender_usdc_ata,
        &accounts.original_lender.to_account_info(),
        loan.terms.principal,
    )?;
    accounts
        .collateral
        .return_collateral(custody, &accounts.borrower.to_account_info())?;

    custody.loan.state = next.state().into();
    custody.loan.lender_resolved = true;
    custody.loan.surplus_resolved = true;
    custody.loan.fee_resolved = true;
    custody.loan.collateral_resolved = true;
    Ok(())
}

pub fn handle_repay(accounts: &mut Repay) -> Result<()> {
    let custody = &mut accounts.custody;
    let loan = &custody.loan;
    require_keys_eq!(custody.actor.key(), loan.borrower, ErrorCode::Unauthorized);
    let next = resume_loan(loan)?
        .transition(Action::Repay, Clock::get()?.unix_timestamp)
        .map_err(map_lifecycle_error)?;

    let terms = loan.terms;
    let lender_due = terms
        .principal
        .checked_add(terms.interest)
        .ok_or(error!(ErrorCode::ArithmeticError))?;
    require!(
        lender_due.checked_add(terms.fee) == Some(terms.repayment_total),
        ErrorCode::InvalidRepaymentAmount
    );
    check_usdc_vault(
        &accounts.borrower_usdc_source.to_account_info(),
        &custody.usdc_mint.key(),
        &loan.borrower,
    )?;
    let treasury = accounts.treasury.to_account_info();
    let treasury_ata = accounts.treasury_usdc_ata.to_account_info();
    require_keys_eq!(
        treasury_ata.key(),
        associated_token::get_associated_token_address_with_program_id(
            treasury.key,
            &custody.usdc_mint.key(),
            &CLASSIC_TOKEN_PROGRAM,
        ),
        ErrorCode::InvalidDestination
    );

    custody.collect_usdc(&accounts.borrower_usdc_source, terms.repayment_total)?;
    if terms.fee > 0 {
        // Routing through custody also pays the fee when the treasury owns the repayment source.
        custody.pay_usdc(&treasury_ata, &treasury, terms.fee)?;
    }
    accounts
        .collateral
        .return_collateral(custody, &custody.actor.to_account_info())?;

    custody.loan.state = next.state().into();
    custody.loan.lender_entitlement = lender_due;
    custody.loan.lender_resolved = false;
    custody.loan.surplus = 0;
    custody.loan.surplus_resolved = true;
    custody.loan.fee_paid = terms.fee;
    custody.loan.fee_resolved = true;
    custody.loan.collateral_resolved = true;
    Ok(())
}

pub fn handle_claim_repay(accounts: &mut ClaimRecovery) -> Result<()> {
    claim_recovery(accounts, LoanState::Repaid, ClaimRecipient::Lender)
}

pub fn handle_claim_proceeds(accounts: &mut ClaimRecovery) -> Result<()> {
    claim_recovery(accounts, LoanState::Liquidated, ClaimRecipient::Lender)
}

pub fn handle_claim_surplus(accounts: &mut ClaimRecovery) -> Result<()> {
    claim_recovery(accounts, LoanState::Liquidated, ClaimRecipient::Borrower)
}

enum ClaimRecipient {
    Lender,
    Borrower,
}

fn claim_recovery(
    accounts: &mut ClaimRecovery,
    state: LoanState,
    recipient: ClaimRecipient,
) -> Result<()> {
    let custody = &mut accounts.custody;
    let loan = &custody.loan;
    let actor = custody.actor.key();
    let recipient_wallet = match recipient {
        ClaimRecipient::Lender => loan.original_lender,
        ClaimRecipient::Borrower => Some(loan.borrower),
    };
    require!(recipient_wallet == Some(actor), ErrorCode::Unauthorized);
    require!(loan.state == state, ErrorCode::InvalidState);

    let (amount, lender_resolved, surplus_resolved) = match recipient {
        ClaimRecipient::Borrower => {
            require!(loan.surplus > 0, ErrorCode::NoSurplus);
            require!(!loan.surplus_resolved, ErrorCode::AlreadyClaimed);
            (loan.surplus, loan.lender_resolved, true)
        }
        ClaimRecipient::Lender => {
            require!(
                !loan.lender_resolved && loan.lender_entitlement > 0,
                ErrorCode::AlreadyClaimed
            );
            (loan.lender_entitlement, true, loan.surplus_resolved)
        }
    };
    let claims_pending =
        !(lender_resolved && surplus_resolved && loan.fee_resolved && loan.collateral_resolved);
    let next = resume_loan(loan)?
        .transition(
            Action::ResolveClaims { claims_pending },
            Clock::get()?.unix_timestamp,
        )
        .map_err(map_lifecycle_error)?;

    custody.pay_usdc(
        &accounts.recipient_usdc_ata,
        &custody.actor.to_account_info(),
        amount,
    )?;
    custody.loan.lender_resolved = lender_resolved;
    custody.loan.surplus_resolved = surplus_resolved;
    custody.loan.state = next.state().into();
    Ok(())
}

fn read_transfer_account(account: &AccountInfo) -> Result<InterfaceTokenAccount> {
    InterfaceTokenAccount::try_deserialize(&mut &account.try_borrow_data()?[..])
}

pub(super) fn transfer_exact<'info>(
    program: Pubkey,
    transfer: anchor_spl::token_interface::TransferChecked<'info>,
    seeds: &[&[&[u8]]],
    amount: u64,
    decimals: u8,
) -> Result<()> {
    let source = transfer.from.clone();
    let destination = transfer.to.clone();
    let source_before = read_transfer_account(&source)?.amount;
    let destination_before = read_transfer_account(&destination)?.amount;
    token_2022::transfer_checked(
        CpiContext::new_with_signer(program, transfer, seeds),
        amount,
        decimals,
    )?;
    require!(
        source_before.checked_sub(read_transfer_account(&source)?.amount) == Some(amount)
            && read_transfer_account(&destination)?
                .amount
                .checked_sub(destination_before)
                == Some(amount),
        ErrorCode::InvalidAmount
    );
    Ok(())
}

#[derive(Accounts)]
pub struct RecoveryUsdc<'info> {
    #[account(mut)]
    pub actor: Signer<'info>,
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
    #[account(
        mut, address = loan.usdc_vault @ ErrorCode::InvalidAccount,
        seeds = [USDC_VAULT_SEED, loan.key().as_ref()], bump,
        token::mint = usdc_mint, token::authority = vault_authority,
        token::token_program = usdc_token_program
    )]
    pub usdc_vault: Box<Account<'info, token::TokenAccount>>,
    #[account(
        address = market.usdc_mint @ ErrorCode::InvalidMint,
        constraint = usdc_mint.decimals == market.usdc_decimals @ ErrorCode::InvalidMint
    )]
    pub usdc_mint: Box<Account<'info, token::Mint>>,
    #[account(address = market.usdc_token_program @ ErrorCode::InvalidTokenProgram)]
    pub usdc_token_program: Program<'info, token::Token>,
    /// CHECK: address-only PDA used to sign token CPIs.
    #[account(
        address = loan.vault_authority @ ErrorCode::InvalidAccount,
        seeds = [VAULT_AUTHORITY_SEED, loan.key().as_ref()], bump = loan.authority_bump
    )]
    pub vault_authority: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
    pub associated_token_program: Program<'info, associated_token::AssociatedToken>,
}

impl<'info> RecoveryUsdc<'info> {
    fn create_payout_ata(
        &self,
        ata: &AccountInfo<'info>,
        recipient: &AccountInfo<'info>,
        mint: &AccountInfo<'info>,
        program: &AccountInfo<'info>,
    ) -> Result<()> {
        create_ata_if_missing(
            &self.actor.to_account_info(),
            ata,
            recipient,
            mint,
            program,
            &self.system_program.to_account_info(),
            &self.associated_token_program,
        )
    }

    pub(super) fn pay_usdc(
        &self,
        to: &AccountInfo<'info>,
        recipient: &AccountInfo<'info>,
        amount: u64,
    ) -> Result<()> {
        self.create_payout_ata(
            to,
            recipient,
            &self.usdc_mint.to_account_info(),
            &self.usdc_token_program,
        )?;
        let loan_key = self.loan.key();
        let seeds: &[&[u8]] = &[
            VAULT_AUTHORITY_SEED,
            loan_key.as_ref(),
            &[self.loan.authority_bump],
        ];
        transfer_exact(
            CLASSIC_TOKEN_PROGRAM,
            token_2022::TransferChecked {
                from: self.usdc_vault.to_account_info(),
                to: to.clone(),
                mint: self.usdc_mint.to_account_info(),
                authority: self.vault_authority.to_account_info(),
            },
            &[seeds],
            amount,
            self.usdc_mint.decimals,
        )
    }

    fn collect_usdc(&self, from: &AccountInfo<'info>, amount: u64) -> Result<()> {
        transfer_exact(
            CLASSIC_TOKEN_PROGRAM,
            token_2022::TransferChecked {
                from: from.clone(),
                to: self.usdc_vault.to_account_info(),
                mint: self.usdc_mint.to_account_info(),
                authority: self.actor.to_account_info(),
            },
            &[],
            amount,
            self.usdc_mint.decimals,
        )
    }
}

#[derive(Accounts)]
pub struct RecoveryCollateral<'info> {
    #[account(mut)]
    pub collateral_vault: Box<InterfaceAccount<'info, InterfaceTokenAccount>>,
    pub collateral_mint: Box<InterfaceAccount<'info, Mint>>,
    pub collateral_token_program: Program<'info, token_2022::Token2022>,
    /// CHECK: create_payout_ata verifies and creates the canonical destination.
    #[account(mut)]
    pub borrower_collateral_ata: UncheckedAccount<'info>,
}

impl<'info> RecoveryCollateral<'info> {
    fn return_collateral(
        &self,
        custody: &RecoveryUsdc<'info>,
        borrower: &AccountInfo<'info>,
    ) -> Result<()> {
        let loan = &custody.loan;
        let loan_key = loan.key();
        let vault = &self.collateral_vault;
        let mint = &self.collateral_mint;
        let vault_key = Pubkey::create_program_address(
            &[
                COLLATERAL_VAULT_SEED,
                loan_key.as_ref(),
                &[loan.collateral_vault_bump],
            ],
            &crate::ID,
        )
        .map_err(|_| error!(ErrorCode::InvalidAccount))?;
        require_keys_eq!(vault_key, vault.key(), ErrorCode::InvalidAccount);
        require_keys_eq!(
            loan.collateral_vault,
            vault.key(),
            ErrorCode::InvalidAccount
        );
        require_keys_eq!(
            mint.key(),
            custody.market.collateral_mint,
            ErrorCode::InvalidMint
        );
        require_eq!(
            mint.decimals,
            custody.market.collateral_decimals,
            ErrorCode::InvalidMint
        );
        require_keys_eq!(
            self.collateral_token_program.key(),
            custody.market.collateral_token_program,
            ErrorCode::InvalidTokenProgram
        );
        require_keys_eq!(
            *vault.to_account_info().owner,
            TOKEN_2022_PROGRAM,
            ErrorCode::InvalidTokenProgram
        );
        require_keys_eq!(
            *mint.to_account_info().owner,
            TOKEN_2022_PROGRAM,
            ErrorCode::InvalidTokenProgram
        );
        require_keys_eq!(vault.mint, mint.key(), ErrorCode::InvalidMint);
        require_keys_eq!(
            vault.owner,
            custody.vault_authority.key(),
            ErrorCode::InvalidAccount
        );
        require!(
            vault.amount >= loan.terms.collateral_amount,
            ErrorCode::CollateralNotSecured
        );

        let to = self.borrower_collateral_ata.to_account_info();
        custody.create_payout_ata(
            &to,
            borrower,
            &mint.to_account_info(),
            &self.collateral_token_program,
        )?;
        let seeds: &[&[u8]] = &[
            VAULT_AUTHORITY_SEED,
            loan_key.as_ref(),
            &[loan.authority_bump],
        ];
        transfer_exact(
            TOKEN_2022_PROGRAM,
            token_2022::TransferChecked {
                from: vault.to_account_info(),
                to,
                mint: mint.to_account_info(),
                authority: custody.vault_authority.to_account_info(),
            },
            &[seeds],
            loan.terms.collateral_amount,
            mint.decimals,
        )
    }
}

#[derive(Accounts)]
pub struct RefundExpired<'info> {
    pub custody: RecoveryUsdc<'info>,
    pub collateral: RecoveryCollateral<'info>,
    /// CHECK: recorded payout wallet, no signature required.
    #[account(address = custody.loan.borrower @ ErrorCode::InvalidAccount)]
    pub borrower: UncheckedAccount<'info>,
    /// CHECK: recorded payout wallet, no signature required.
    #[account(constraint = Some(original_lender.key()) == custody.loan.original_lender @ ErrorCode::InvalidAccount)]
    pub original_lender: UncheckedAccount<'info>,
    /// CHECK: verified as the original lender's canonical USDC ATA before payout.
    #[account(mut)]
    pub lender_usdc_ata: UncheckedAccount<'info>,
}

#[derive(Accounts)]
pub struct Repay<'info> {
    pub custody: RecoveryUsdc<'info>,
    pub collateral: RecoveryCollateral<'info>,
    /// CHECK: token program, mint and borrower authority are verified before debit.
    #[account(mut)]
    pub borrower_usdc_source: UncheckedAccount<'info>,
    /// CHECK: fixed treasury payout wallet, no signature required.
    #[account(address = custody.market.treasury_wallet @ ErrorCode::InvalidDestination)]
    pub treasury: UncheckedAccount<'info>,
    /// CHECK: validated as the fixed treasury's canonical USDC ATA.
    #[account(mut)]
    pub treasury_usdc_ata: UncheckedAccount<'info>,
}

#[derive(Accounts)]
pub struct ClaimRecovery<'info> {
    pub custody: RecoveryUsdc<'info>,
    /// CHECK: verified as the authorized actor's canonical USDC ATA before payout.
    #[account(mut)]
    pub recipient_usdc_ata: UncheckedAccount<'info>,
}
