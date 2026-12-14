//! Requirement tests for IX-08 fund_loan and IX-09 draw_down.
mod common;

use collateralized_lending::TermsV1;
use common::loans::*;
use common::market::*;
use solana_signer::Signer;

fn fund_fixture_terms(
    fx: &mut LoanFixture,
) -> (Pubkey, Pubkey, Pubkey, Pubkey, Pubkey, Pubkey, TermsV1) {
    let borrower_key = fx.borrower.pubkey();
    let (request, _) = request_pda(fx.ids.market, 0);
    let (loan, _, authority, _, collateral_vault, _, usdc_vault, _, receipt_mint, _) =
        loan_pdas(request);
    let create = send(
        &mut fx.fx.svm,
        &fx.borrower,
        &[&fx.borrower],
        create_request_ix(
            fx.ids,
            borrower_key,
            0,
            100_000_000,
            5_625_000_000,
            100,
            3_600,
        ),
    );
    assert!(create.is_ok(), "setup request failed: {create:?}");
    let market = read_market(&fx.fx.svm, fx.ids.market).unwrap();
    let bounds = collateralized_lending::QuoteBounds {
        min_principal: market.limits.min_principal,
        max_principal: market.limits.max_principal,
        min_duration_seconds: market.limits.min_duration_seconds,
        max_duration_seconds: market.limits.max_duration_seconds,
        max_term_rate_bps: market.limits.max_term_rate_bps,
    };
    let terms = collateralized_lending::quote_terms(
        &bounds,
        100_000_000,
        5_625_000_000,
        INITIAL_PRICE,
        market.volatility_buffer_bps,
        market.max_ltv_bps,
        100,
        market.fee_bps,
        3_600,
    )
    .expect("spec example terms");
    let accept = send(
        &mut fx.fx.svm,
        &fx.borrower,
        &[&fx.borrower],
        accept_and_deposit_ix(
            fx.ids,
            borrower_key,
            request,
            loan,
            collateral_vault,
            authority,
            fx.borrower_source,
            &terms,
        ),
    );
    assert!(accept.is_ok(), "setup accept failed: {accept:?}");
    (
        request,
        loan,
        authority,
        collateral_vault,
        usdc_vault,
        receipt_mint,
        terms,
    )
}

#[allow(clippy::too_many_arguments)]
fn fund_loan(
    fx: &mut LoanFixture,
    request: Pubkey,
    loan: Pubkey,
    authority: Pubkey,
    collateral_vault: Pubkey,
    usdc_vault: Pubkey,
    receipt_mint: Pubkey,
    terms: &TermsV1,
) -> Pubkey {
    // Canonical lender ATA for the receipt mint; the handler creates it.
    let lender_receipt_ata =
        ata_address(&fx.lender.pubkey(), &receipt_mint, &CLASSIC_TOKEN_PROGRAM);
    let result = send(
        &mut fx.fx.svm,
        &fx.lender,
        &[&fx.lender],
        fund_loan_ix(
            fx.ids,
            fx.lender.pubkey(),
            request,
            loan,
            collateral_vault,
            authority,
            usdc_vault,
            fx.lender_source,
            receipt_mint,
            lender_receipt_ata,
            terms,
        ),
    );
    assert!(result.is_ok(), "fund failed: {result:?}");
    lender_receipt_ata
}

#[test]
fn req_17_req_52_fund_loan_moves_principal_issues_one_receipt_and_revokes_mint() {
    let mut fx = setup();
    let (request, loan, authority, collateral_vault, usdc_vault, receipt_mint, terms) =
        fund_fixture_terms(&mut fx);
    let lender_key = fx.lender.pubkey();
    let lender_before = token_balance(&fx.fx.svm, &fx.lender_source);
    let lender_receipt_ata = fund_loan(
        &mut fx,
        request,
        loan,
        authority,
        collateral_vault,
        usdc_vault,
        receipt_mint,
        &terms,
    );
    assert_eq!(
        token_balance(&fx.fx.svm, &fx.lender_source),
        lender_before - 5_625_000_000,
        "lender not debited exactly"
    );
    assert_eq!(
        token_balance(&fx.fx.svm, &usdc_vault),
        5_625_000_000,
        "debt vault not credited exactly"
    );
    assert_eq!(
        token_balance(&fx.fx.svm, &lender_receipt_ata),
        1,
        "receipt not issued"
    );
    let mint_data = fx
        .fx
        .svm
        .get_account(&receipt_mint)
        .expect("receipt mint")
        .data;
    let supply = u64::from_le_bytes(mint_data[36..44].try_into().unwrap());
    assert_eq!(supply, 1, "receipt supply is not one");
    assert_eq!(mint_data[44], 0, "receipt decimals are not zero");
    assert!(
        mint_data[..4] == [0; 4],
        "receipt mint authority was not revoked"
    );
    let stored = read_loan(&fx.fx.svm, loan).unwrap();
    assert_eq!(stored.state, LoanStateBytes::Funded);
    assert_eq!(stored.original_lender, Some(lender_key));
    assert_eq!(stored.terms, terms);
    assert_eq!(stored.usdc_vault, usdc_vault);
    assert_eq!(stored.receipt_mint, Some(receipt_mint));
    assert_eq!(stored.usdc_vault_rent_payer, Some(lender_key));
    assert_eq!(
        stored.draw_deadline,
        stored.funded_at.map(|funded| funded + 86_400)
    );
    assert!(stored.funded_at.is_some());
}

#[test]
fn req_14_req_52_fund_rechecks_current_ltv_without_repricing() {
    let mut fx = setup();
    let (request, loan, authority, collateral_vault, usdc_vault, receipt_mint, terms) =
        fund_fixture_terms(&mut fx);
    // Halve the price after acceptance: stored interest/fee stay exact, but
    // current eligibility fails.
    let admin = fx.fx.bootstrap.insecure_clone();
    let republish = send(
        &mut fx.fx.svm,
        &admin,
        &[&admin],
        refresh_oracle_ix(fx.ids.market, fx.ids.oracle, admin.pubkey(), 62_500_000, 0),
    );
    assert!(republish.is_ok(), "oracle setup failed: {republish:?}");
    // Canonical lender ATA for the receipt mint; the handler creates it.
    let lender_receipt_ata =
        ata_address(&fx.lender.pubkey(), &receipt_mint, &CLASSIC_TOKEN_PROGRAM);
    let result = send(
        &mut fx.fx.svm,
        &fx.lender,
        &[&fx.lender],
        fund_loan_ix(
            fx.ids,
            fx.lender.pubkey(),
            request,
            loan,
            collateral_vault,
            authority,
            usdc_vault,
            fx.lender_source,
            receipt_mint,
            lender_receipt_ata,
            &terms,
        ),
    );
    assert!(
        result
            .as_ref()
            .is_err_and(|error| error.contains("LtvExceeded")),
        "stale-eligibility fund accepted: {result:?}"
    );
    assert!(fx.fx.svm.get_account(&usdc_vault).is_none());
    assert!(fx.fx.svm.get_account(&receipt_mint).is_none());
    assert_eq!(
        read_loan(&fx.fx.svm, loan).unwrap().state,
        LoanStateBytes::Accepted
    );
}

#[test]
fn req_36_req_39_fund_rejects_expired_replayed_or_mismatched_terms() {
    let mut fx = setup();
    let (request, loan, authority, collateral_vault, usdc_vault, receipt_mint, terms) =
        fund_fixture_terms(&mut fx);
    // Wrong expected terms.
    let mut tampered = terms;
    tampered.principal -= 1;
    let lender_receipt_ata =
        ata_address(&fx.lender.pubkey(), &receipt_mint, &CLASSIC_TOKEN_PROGRAM);
    let mismatch = send(
        &mut fx.fx.svm,
        &fx.lender,
        &[&fx.lender],
        fund_loan_ix(
            fx.ids,
            fx.lender.pubkey(),
            request,
            loan,
            collateral_vault,
            authority,
            usdc_vault,
            fx.lender_source,
            receipt_mint,
            lender_receipt_ata,
            &tampered,
        ),
    );
    assert!(
        mismatch
            .as_ref()
            .is_err_and(|error| error.contains("TermsMismatch")),
        "mismatched terms funded: {mismatch:?}"
    );
    // Past the funding deadline.
    let mut clock = read_clock(&fx.fx.svm);
    clock.unix_timestamp += 604_800;
    set_clock(&mut fx.fx.svm, &clock);
    let expired = send(
        &mut fx.fx.svm,
        &fx.lender,
        &[&fx.lender],
        fund_loan_ix(
            fx.ids,
            fx.lender.pubkey(),
            request,
            loan,
            collateral_vault,
            authority,
            usdc_vault,
            fx.lender_source,
            receipt_mint,
            lender_receipt_ata,
            &terms,
        ),
    );
    assert!(
        expired
            .as_ref()
            .is_err_and(|error| error.contains("RequestExpired")),
        "expired funding accepted: {expired:?}"
    );
    // A funded loan cannot fund again.
    let mut clock = read_clock(&fx.fx.svm);
    clock.unix_timestamp -= 604_800;
    set_clock(&mut fx.fx.svm, &clock);
    fund_loan(
        &mut fx,
        request,
        loan,
        authority,
        collateral_vault,
        usdc_vault,
        receipt_mint,
        &terms,
    );
    let replay = send(
        &mut fx.fx.svm,
        &fx.lender,
        &[&fx.lender],
        fund_loan_ix(
            fx.ids,
            fx.lender.pubkey(),
            request,
            loan,
            collateral_vault,
            authority,
            usdc_vault,
            fx.lender_source,
            receipt_mint,
            lender_receipt_ata,
            &terms,
        ),
    );
    assert!(replay.is_err(), "second funding succeeded");
}

#[test]
fn req_16_req_24_req_37_draw_down_pays_exact_principal_and_activates() {
    let mut fx = setup();
    let (request, loan, authority, collateral_vault, usdc_vault, receipt_mint, terms) =
        fund_fixture_terms(&mut fx);
    fund_loan(
        &mut fx,
        request,
        loan,
        authority,
        collateral_vault,
        usdc_vault,
        receipt_mint,
        &terms,
    );
    let borrower_key = fx.borrower.pubkey();
    // Canonical borrower USDC ATA; the handler creates it idempotently.
    let borrower_ata = ata_address(&borrower_key, &fx.ids.usdc_mint, &CLASSIC_TOKEN_PROGRAM);
    let wrong_borrower = send(
        &mut fx.fx.svm,
        &fx.lender,
        &[&fx.lender],
        draw_down_ix(
            fx.ids,
            fx.lender.pubkey(),
            loan,
            collateral_vault,
            usdc_vault,
            authority,
            borrower_ata,
            &terms,
        ),
    );
    assert!(wrong_borrower
        .as_ref()
        .is_err_and(|error| error.contains("Unauthorized")));
    let original_collateral = fx.fx.svm.get_account(&collateral_vault).unwrap();
    let mut unsecured = original_collateral.clone();
    unsecured.data[64..72].copy_from_slice(&(terms.collateral_amount - 1).to_le_bytes());
    fx.fx.svm.set_account(collateral_vault, unsecured).unwrap();
    let missing_collateral = send(
        &mut fx.fx.svm,
        &fx.borrower,
        &[&fx.borrower],
        draw_down_ix(
            fx.ids,
            borrower_key,
            loan,
            collateral_vault,
            usdc_vault,
            authority,
            borrower_ata,
            &terms,
        ),
    );
    assert!(missing_collateral
        .as_ref()
        .is_err_and(|error| error.contains("CollateralNotSecured")));
    assert_eq!(
        read_loan(&fx.fx.svm, loan).unwrap().state,
        LoanStateBytes::Funded
    );
    assert!(fx.fx.svm.get_account(&borrower_ata).is_none());
    fx.fx
        .svm
        .set_account(collateral_vault, original_collateral)
        .unwrap();

    let vault_before = token_balance(&fx.fx.svm, &usdc_vault);
    let result = send(
        &mut fx.fx.svm,
        &fx.borrower,
        &[&fx.borrower],
        draw_down_ix(
            fx.ids,
            borrower_key,
            loan,
            collateral_vault,
            usdc_vault,
            authority,
            borrower_ata,
            &terms,
        ),
    );
    assert!(result.is_ok(), "drawdown failed: {result:?}");
    assert_eq!(
        token_balance(&fx.fx.svm, &borrower_ata),
        5_625_000_000,
        "borrower not paid exactly"
    );
    assert_eq!(
        token_balance(&fx.fx.svm, &usdc_vault),
        vault_before - 5_625_000_000,
        "vault not debited exactly"
    );
    let stored = read_loan(&fx.fx.svm, loan).unwrap();
    assert_eq!(stored.state, LoanStateBytes::Active);
    assert!(stored.drawn_at.is_some());
    assert_eq!(
        stored.maturity,
        stored.drawn_at.map(|drawn| drawn + 3_600),
        "maturity must be drawn_at + duration"
    );
    // Collateral stays secured; terms never repriced.
    assert_eq!(stored.terms, terms);
    assert_eq!(token_balance(&fx.fx.svm, &collateral_vault), 100_000_000);
}

#[test]
fn req_36_req_38_draw_down_rejects_wrong_state_terms_and_deadline() {
    let mut fx = setup();
    let (request, loan, authority, collateral_vault, usdc_vault, receipt_mint, terms) =
        fund_fixture_terms(&mut fx);
    let borrower_key = fx.borrower.pubkey();
    let borrower_ata = ata_address(&borrower_key, &fx.ids.usdc_mint, &CLASSIC_TOKEN_PROGRAM);
    // Unfunded (Accepted) loan cannot draw.
    let unfunded = send(
        &mut fx.fx.svm,
        &fx.borrower,
        &[&fx.borrower],
        draw_down_ix(
            fx.ids,
            borrower_key,
            loan,
            collateral_vault,
            usdc_vault,
            authority,
            borrower_ata,
            &terms,
        ),
    );
    assert!(
        unfunded
            .as_ref()
            .is_err_and(|error| error.contains("InvalidState")),
        "unfunded drawdown accepted: {unfunded:?}"
    );
    fund_loan(
        &mut fx,
        request,
        loan,
        authority,
        collateral_vault,
        usdc_vault,
        receipt_mint,
        &terms,
    );
    // Wrong expected terms.
    let mut tampered = terms;
    tampered.duration_seconds += 1;
    let mismatch = send(
        &mut fx.fx.svm,
        &fx.borrower,
        &[&fx.borrower],
        draw_down_ix(
            fx.ids,
            borrower_key,
            loan,
            collateral_vault,
            usdc_vault,
            authority,
            borrower_ata,
            &tampered,
        ),
    );
    assert!(
        mismatch
            .as_ref()
            .is_err_and(|error| error.contains("TermsMismatch")),
        "mismatched drawdown accepted: {mismatch:?}"
    );
    // At and after the draw deadline, drawdown fails.
    let stored = read_loan(&fx.fx.svm, loan).unwrap();
    let deadline = stored.draw_deadline.unwrap();
    let mut clock = read_clock(&fx.fx.svm);
    clock.unix_timestamp = deadline;
    set_clock(&mut fx.fx.svm, &clock);
    let at_deadline = send(
        &mut fx.fx.svm,
        &fx.borrower,
        &[&fx.borrower],
        draw_down_ix(
            fx.ids,
            borrower_key,
            loan,
            collateral_vault,
            usdc_vault,
            authority,
            borrower_ata,
            &terms,
        ),
    );
    assert!(
        at_deadline
            .as_ref()
            .is_err_and(|error| error.contains("DrawdownExpired")),
        "deadline drawdown accepted: {at_deadline:?}"
    );
    assert_eq!(
        read_loan(&fx.fx.svm, loan).unwrap().state,
        LoanStateBytes::Funded,
        "failed drawdown changed state"
    );
    assert_eq!(token_balance(&fx.fx.svm, &usdc_vault), 5_625_000_000);
}

#[test]
fn req_56_draw_down_skips_ltv_but_checks_fresh_oracle_and_custody() {
    let mut fx = setup();
    let (request, loan, authority, collateral_vault, usdc_vault, receipt_mint, terms) =
        fund_fixture_terms(&mut fx);
    fund_loan(
        &mut fx,
        request,
        loan,
        authority,
        collateral_vault,
        usdc_vault,
        receipt_mint,
        &terms,
    );
    // Crash the price after funding: drawdown still succeeds (no LTV gate).
    let admin = fx.fx.bootstrap.insecure_clone();
    let republish = send(
        &mut fx.fx.svm,
        &admin,
        &[&admin],
        refresh_oracle_ix(fx.ids.market, fx.ids.oracle, admin.pubkey(), 1, 0),
    );
    assert!(republish.is_ok(), "oracle setup failed: {republish:?}");
    let borrower_key = fx.borrower.pubkey();
    let borrower_ata = ata_address(&borrower_key, &fx.ids.usdc_mint, &CLASSIC_TOKEN_PROGRAM);
    let crashed = send(
        &mut fx.fx.svm,
        &fx.borrower,
        &[&fx.borrower],
        draw_down_ix(
            fx.ids,
            borrower_key,
            loan,
            collateral_vault,
            usdc_vault,
            authority,
            borrower_ata,
            &terms,
        ),
    );
    assert!(crashed.is_ok(), "drawdown repriced LTV: {crashed:?}");
    // A second draw is impossible.
    let again = send(
        &mut fx.fx.svm,
        &fx.borrower,
        &[&fx.borrower],
        draw_down_ix(
            fx.ids,
            borrower_key,
            loan,
            collateral_vault,
            usdc_vault,
            authority,
            borrower_ata,
            &terms,
        ),
    );
    assert!(again.is_err(), "second drawdown succeeded");
}
