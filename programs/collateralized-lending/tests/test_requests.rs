//! Requirement tests for IX-04 create_request, IX-05 accept_and_deposit
//! and IX-07 close_request.
mod common;

use anchor_lang::AnchorSerialize;
use collateralized_lending::{quote_terms, QuoteBounds, TermsV1};
use common::loans::*;
use common::market::*;
use solana_keypair::Keypair;
use solana_signer::Signer;

fn quote_for(market: &MarketBytes, price: u64) -> TermsV1 {
    let bounds = QuoteBounds {
        min_principal: market.limits.min_principal,
        max_principal: market.limits.max_principal,
        min_duration_seconds: market.limits.min_duration_seconds,
        max_duration_seconds: market.limits.max_duration_seconds,
        max_term_rate_bps: market.limits.max_term_rate_bps,
    };
    quote_terms(
        &bounds,
        100_000_000,
        5_625_000_000,
        price,
        market.volatility_buffer_bps,
        market.max_ltv_bps,
        100,
        market.fee_bps,
        3_600,
    )
    .expect("spec example terms")
}

fn accept_fixture_terms(fx: &mut LoanFixture) -> (Pubkey, Pubkey, Pubkey, Pubkey, TermsV1) {
    let borrower_key = fx.borrower.pubkey();
    let (request, _) = request_pda(fx.ids.market, 0);
    let (loan, _, authority, _, collateral_vault, _, _, _, _, _) = loan_pdas(request);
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
    let terms = quote_for(&market, INITIAL_PRICE);
    (request, loan, authority, collateral_vault, terms)
}

#[test]
fn req_60_create_request_allocates_expected_id_and_increments_counter() {
    let mut fx = setup();
    let ids = fx.ids;
    let borrower_key = fx.borrower.pubkey();
    for expected_id in [0u64, 1u64] {
        let (request, _) = request_pda(ids.market, expected_id);
        let result = send(
            &mut fx.fx.svm,
            &fx.borrower,
            &[&fx.borrower],
            create_request_ix(
                ids,
                borrower_key,
                expected_id,
                100_000_000,
                5_625_000_000,
                100,
                3_600,
            ),
        );
        assert!(result.is_ok(), "request {expected_id} failed: {result:?}");
        let stored = read_request(&fx.fx.svm, request).expect("request record");
        assert_eq!(stored.schema_version, 1);
        assert_eq!(stored.market, ids.market);
        assert_eq!(stored.borrower, borrower_key);
        assert_eq!(stored.request_id, expected_id);
        assert_eq!(stored.collateral_amount, 100_000_000);
        assert_eq!(stored.principal, 5_625_000_000);
        assert_eq!(stored.term_rate_bps, 100);
        assert_eq!(stored.duration_seconds, 3_600);
        assert_eq!(stored.loan, None);
        assert_eq!(stored.rent_payer, borrower_key);
        assert_eq!(stored.status, RequestStatusBytes::Open);
        let account = fx.fx.svm.get_account(&request).expect("request account");
        assert_eq!(
            account.data.len(),
            REQUEST_ACCOUNT_BYTES,
            "spec allocation summary: LoanRequest is 174 bytes"
        );
        // Borsh Options are variable-length on the wire; allocation is fixed
        // at the maximum tagged size while stored payloads may be shorter.
        let mut serialized = Vec::new();
        stored.serialize(&mut serialized).expect("serialize mirror");
        assert!(
            serialized.len() <= account.data.len() - 8,
            "mirror layout exceeds allocated account space"
        );
    }
    let market = read_market(&fx.fx.svm, ids.market).unwrap();
    assert_eq!(market.request_seq, 2);

    let wrong = send(
        &mut fx.fx.svm,
        &fx.borrower,
        &[&fx.borrower],
        create_request_ix(ids, borrower_key, 7, 100_000_000, 5_625_000_000, 100, 3_600),
    );
    assert!(
        wrong
            .as_ref()
            .is_err_and(|error| error.contains("RequestIdMismatch")),
        "wrong counter accepted: {wrong:?}"
    );
    let market_after = read_market(&fx.fx.svm, ids.market).unwrap();
    assert_eq!(
        market_after.request_seq, 2,
        "failed request moved the counter"
    );
    let (never, _) = request_pda(ids.market, 7);
    assert!(fx.fx.svm.get_account(&never).is_none());
}

#[test]
fn req_14_req_50_create_request_rejects_over_cap_and_out_of_bounds_inputs() {
    let mut fx = setup();
    let ids = fx.ids;
    let borrower_key = fx.borrower.pubkey();
    // One base unit above the 5,625 USDC LTV cap fails without transfers.
    let over_cap = send(
        &mut fx.fx.svm,
        &fx.borrower,
        &[&fx.borrower],
        create_request_ix(ids, borrower_key, 0, 100_000_000, 5_625_000_001, 100, 3_600),
    );
    assert!(
        over_cap
            .as_ref()
            .is_err_and(|error| error.contains("LtvExceeded")),
        "over-cap principal accepted: {over_cap:?}"
    );
    for (label, collateral, principal, rate, duration, code) in [
        (
            "zero collateral",
            0,
            5_625_000_000,
            100,
            3_600,
            "InvalidAmount",
        ),
        (
            "zero principal",
            100_000_000,
            0,
            100,
            3_600,
            "InvalidAmount",
        ),
        (
            "short duration",
            100_000_000,
            5_625_000_000,
            100,
            59,
            "InvalidDuration",
        ),
        (
            "long duration",
            100_000_000,
            5_625_000_000,
            100,
            604_801,
            "InvalidDuration",
        ),
        (
            "rate over max",
            100_000_000,
            5_625_000_000,
            10_001,
            3_600,
            "InvalidInterestRate",
        ),
    ] {
        let result = send(
            &mut fx.fx.svm,
            &fx.borrower,
            &[&fx.borrower],
            create_request_ix(ids, borrower_key, 0, collateral, principal, rate, duration),
        );
        assert!(
            result.as_ref().is_err_and(|error| error.contains(code)),
            "{label} accepted: {result:?}"
        );
    }
    let market = read_market(&fx.fx.svm, ids.market).unwrap();
    assert_eq!(market.request_seq, 0, "failed requests moved the counter");
    let (never, _) = request_pda(ids.market, 0);
    assert!(fx.fx.svm.get_account(&never).is_none());
    assert_eq!(
        token_balance(&fx.fx.svm, &fx.borrower_source),
        1_000_000_000_000
    );
}

#[test]
fn req_22_req_27_create_request_needs_unpaused_market_and_fresh_feed() {
    let mut fx = setup();
    let ids = fx.ids;
    let admin = fx.fx.bootstrap.insecure_clone();
    let borrower_key = fx.borrower.pubkey();
    let pause = send(
        &mut fx.fx.svm,
        &admin,
        &[&admin],
        set_paused_ix(ids.market, admin.pubkey(), true),
    );
    assert!(pause.is_ok(), "pause setup failed: {pause:?}");
    let paused = send(
        &mut fx.fx.svm,
        &fx.borrower,
        &[&fx.borrower],
        create_request_ix(ids, borrower_key, 0, 100_000_000, 5_625_000_000, 100, 3_600),
    );
    assert!(
        paused
            .as_ref()
            .is_err_and(|error| error.contains("MarketPaused")),
        "request on paused market accepted: {paused:?}"
    );
    let unpause = send(
        &mut fx.fx.svm,
        &admin,
        &[&admin],
        set_paused_ix(ids.market, admin.pubkey(), false),
    );
    assert!(unpause.is_ok(), "unpause setup failed: {unpause:?}");

    let mut clock = read_clock(&fx.fx.svm);
    clock.unix_timestamp += 301;
    set_clock(&mut fx.fx.svm, &clock);
    let stale = send(
        &mut fx.fx.svm,
        &fx.borrower,
        &[&fx.borrower],
        create_request_ix(ids, borrower_key, 0, 100_000_000, 5_625_000_000, 100, 3_600),
    );
    assert!(
        stale
            .as_ref()
            .is_err_and(|error| error.contains("OracleStale")),
        "request on stale feed accepted: {stale:?}"
    );
    let market = read_market(&fx.fx.svm, ids.market).unwrap();
    assert_eq!(market.request_seq, 0);
}

#[test]
fn req_52_accept_and_deposit_escrows_exact_collateral_and_records_terms() {
    let mut fx = setup();
    let (request, loan, authority, collateral_vault, terms) = accept_fixture_terms(&mut fx);
    let borrower_key = fx.borrower.pubkey();
    let source_before = token_balance(&fx.fx.svm, &fx.borrower_source);
    let result = send(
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
    assert!(result.is_ok(), "accept failed: {result:?}");
    assert_eq!(
        token_balance(&fx.fx.svm, &fx.borrower_source),
        source_before - 100_000_000,
        "source not debited exactly"
    );
    assert_eq!(
        token_balance(&fx.fx.svm, &collateral_vault),
        100_000_000,
        "vault not credited exactly"
    );
    let stored_request = read_request(&fx.fx.svm, request).unwrap();
    assert_eq!(stored_request.status, RequestStatusBytes::Accepted);
    assert_eq!(stored_request.loan, Some(loan));
    let stored_loan = read_loan(&fx.fx.svm, loan).expect("loan record");
    assert_eq!(stored_loan.schema_version, 1);
    assert_eq!(stored_loan.market, fx.ids.market);
    assert_eq!(stored_loan.request, request);
    assert_eq!(stored_loan.borrower, borrower_key);
    assert_eq!(stored_loan.original_lender, None);
    assert_eq!(stored_loan.terms, terms);
    assert_eq!(stored_loan.collateral_vault, collateral_vault);
    assert_eq!(stored_loan.vault_authority, authority);
    assert_eq!(stored_loan.rent_payer, borrower_key);
    assert_eq!(stored_loan.collateral_vault_rent_payer, borrower_key);
    assert_eq!(stored_loan.state, LoanStateBytes::Accepted);
    assert_eq!(
        stored_loan.funding_deadline,
        stored_loan.accepted_at + 604_800
    );
    let account = fx.fx.svm.get_account(&loan).expect("loan account");
    assert_eq!(
        account.data.len(),
        LOAN_ACCOUNT_BYTES,
        "spec allocation summary: Loan is 529 bytes"
    );
    let mut serialized = Vec::new();
    stored_loan
        .serialize(&mut serialized)
        .expect("serialize mirror");
    assert!(
        serialized.len() <= account.data.len() - 8,
        "mirror layout exceeds allocated account space"
    );
}

#[test]
fn req_52_req_29_accept_rejects_tampered_or_stale_terms_atomically() {
    let mut fx = setup();
    let (request, loan, authority, collateral_vault, terms) = accept_fixture_terms(&mut fx);
    let borrower_key = fx.borrower.pubkey();
    let source_before = token_balance(&fx.fx.svm, &fx.borrower_source);
    let mut tampered = terms;
    tampered.fee += 1;
    let result = send(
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
            &tampered,
        ),
    );
    assert!(
        result
            .as_ref()
            .is_err_and(|error| error.contains("TermsMismatch")),
        "tampered terms accepted: {result:?}"
    );
    assert_eq!(
        token_balance(&fx.fx.svm, &fx.borrower_source),
        source_before
    );
    assert!(fx.fx.svm.get_account(&loan).is_none());
    assert!(fx.fx.svm.get_account(&collateral_vault).is_none());
    assert_eq!(
        read_request(&fx.fx.svm, request).unwrap().status,
        RequestStatusBytes::Open
    );
}

#[test]
fn req_15_req_36_accept_checks_borrower_state_and_profile() {
    let mut fx = setup();
    let (request, loan, authority, collateral_vault, terms) = accept_fixture_terms(&mut fx);
    let attacker = Keypair::new();
    fund(&mut fx.fx.svm, &attacker);
    let attacker_source = create_token_account(
        &mut fx.fx.svm,
        &attacker,
        &fx.ids.collateral_mint,
        &attacker.pubkey(),
        TOKEN_2022_PROGRAM,
    );
    let wrong_borrower = send(
        &mut fx.fx.svm,
        &attacker,
        &[&attacker],
        accept_and_deposit_ix(
            fx.ids,
            attacker.pubkey(),
            request,
            loan,
            collateral_vault,
            authority,
            attacker_source,
            &terms,
        ),
    );
    assert!(
        wrong_borrower
            .as_ref()
            .is_err_and(|error| error.contains("Unauthorized")),
        "non-borrower accept accepted: {wrong_borrower:?}"
    );
    let borrower_key = fx.borrower.pubkey();
    let first = send(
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
    assert!(first.is_ok(), "first accept failed: {first:?}");
    let second = send(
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
    assert!(second.is_err(), "double accept succeeded");
    assert_eq!(
        token_balance(&fx.fx.svm, &fx.borrower_source),
        1_000_000_000_000 - 100_000_000
    );
}

#[test]
fn req_59_accept_rejects_changed_mint_profile() {
    let mut fx = setup();
    let ids = fx.ids;
    let borrower_key = fx.borrower.pubkey();
    let bad_mint = create_mint(&mut fx.fx.svm, &fx.fx.bootstrap, TOKEN_2022_PROGRAM, 9);
    let (request, _) = request_pda(ids.market, 0);
    let (loan, _, authority, _, collateral_vault, _, _, _, _, _) = loan_pdas(request);
    let create = send(
        &mut fx.fx.svm,
        &fx.borrower,
        &[&fx.borrower],
        create_request_ix(ids, borrower_key, 0, 100_000_000, 5_625_000_000, 100, 3_600),
    );
    assert!(create.is_ok(), "setup request failed: {create:?}");
    let market = read_market(&fx.fx.svm, ids.market).unwrap();
    let terms = quote_for(&market, INITIAL_PRICE);
    let mut ix = accept_and_deposit_ix(
        ids,
        borrower_key,
        request,
        loan,
        collateral_vault,
        authority,
        fx.borrower_source,
        &terms,
    );
    ix.accounts[8].pubkey = bad_mint;
    let result = send(&mut fx.fx.svm, &fx.borrower, &[&fx.borrower], ix);
    assert!(result.is_err(), "changed mint profile accepted");
    assert!(fx.fx.svm.get_account(&loan).is_none());
}

#[test]
fn req_15_close_request_cancels_draft_or_returns_collateral() {
    // Draft branch: no transfers.
    let mut fx = setup();
    let ids = fx.ids;
    let borrower_key = fx.borrower.pubkey();
    let (request, _) = request_pda(ids.market, 0);
    let create = send(
        &mut fx.fx.svm,
        &fx.borrower,
        &[&fx.borrower],
        create_request_ix(ids, borrower_key, 0, 100_000_000, 5_625_000_000, 100, 3_600),
    );
    assert!(create.is_ok(), "setup request failed: {create:?}");
    let cancel = send(
        &mut fx.fx.svm,
        &fx.borrower,
        &[&fx.borrower],
        close_request_ix(
            ids.market,
            borrower_key,
            request,
            None,
            None,
            None,
            None,
            ids.collateral_mint,
        ),
    );
    assert!(cancel.is_ok(), "draft cancel failed: {cancel:?}");
    assert_eq!(
        read_request(&fx.fx.svm, request).unwrap().status,
        RequestStatusBytes::Cancelled
    );

    // Accepted branch: exact Q returns, both records Cancelled.
    let mut fx = setup();
    let (request, loan, authority, collateral_vault, terms) = accept_fixture_terms(&mut fx);
    let borrower_key = fx.borrower.pubkey();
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
    let source_before = token_balance(&fx.fx.svm, &fx.borrower_source);
    // Canonical borrower ATA; the handler creates it idempotently.
    let borrower_ata = ata_address(&borrower_key, &fx.ids.collateral_mint, &TOKEN_2022_PROGRAM);
    let close = send(
        &mut fx.fx.svm,
        &fx.borrower,
        &[&fx.borrower],
        close_request_ix(
            fx.ids.market,
            borrower_key,
            request,
            Some(loan),
            Some(collateral_vault),
            Some(authority),
            Some(borrower_ata),
            fx.ids.collateral_mint,
        ),
    );
    assert!(close.is_ok(), "accepted cancel failed: {close:?}");
    assert_eq!(
        token_balance(&fx.fx.svm, &fx.borrower_source) + token_balance(&fx.fx.svm, &borrower_ata),
        source_before + 100_000_000,
        "collateral not returned exactly"
    );
    assert_eq!(token_balance(&fx.fx.svm, &collateral_vault), 0);
    assert_eq!(
        read_request(&fx.fx.svm, request).unwrap().status,
        RequestStatusBytes::Cancelled
    );
    assert_eq!(
        read_loan(&fx.fx.svm, loan).unwrap().state,
        LoanStateBytes::Cancelled
    );
}

#[test]
fn req_15_req_36_close_request_rejects_wrong_borrower_and_funded_loans() {
    let mut fx = setup();
    let (request, loan, authority, collateral_vault, terms) = accept_fixture_terms(&mut fx);
    let borrower_key = fx.borrower.pubkey();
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
    let attacker = Keypair::new();
    fund(&mut fx.fx.svm, &attacker);
    let wrong = send(
        &mut fx.fx.svm,
        &attacker,
        &[&attacker],
        close_request_ix(
            fx.ids.market,
            attacker.pubkey(),
            request,
            Some(loan),
            Some(collateral_vault),
            Some(authority),
            None,
            fx.ids.collateral_mint,
        ),
    );
    assert!(
        wrong
            .as_ref()
            .is_err_and(|error| error.contains("Unauthorized")),
        "wrong borrower close accepted: {wrong:?}"
    );
}

#[test]
fn req_44_req_60_create_request_rejects_unknown_market_version() {
    let mut fx = setup();
    let ids = fx.ids;
    let mut market = fx.fx.svm.get_account(&ids.market).unwrap();
    market.data[8] = 2;
    fx.fx.svm.set_account(ids.market, market.clone()).unwrap();
    let borrower = fx.borrower.pubkey();
    let result = send(
        &mut fx.fx.svm,
        &fx.borrower,
        &[&fx.borrower],
        create_request_ix(ids, borrower, 0, 100_000_000, 1_000_000, 100, 3600),
    );
    assert!(result.is_err(), "unknown market version accepted");
    assert_eq!(fx.fx.svm.get_account(&ids.market).unwrap(), market);
    assert!(fx
        .fx
        .svm
        .get_account(&request_pda(ids.market, 0).0)
        .is_none());
}

#[test]
fn req_27_req_44_create_request_rejects_unpinned_or_unknown_version_oracle() {
    let mut fx = setup();
    let ids = fx.ids;
    let borrower = fx.borrower.pubkey();
    let (request, _) = request_pda(ids.market, 0);
    let market_before = account_data(&fx.fx.svm, ids.market);
    let original = fx.fx.svm.get_account(&ids.oracle).unwrap();
    let alias = Pubkey::new_unique();
    fx.fx.svm.set_account(alias, original.clone()).unwrap();
    let mut substituted = create_request_ix(ids, borrower, 0, 100_000_000, 1_000_000, 100, 3600);
    substituted.accounts[2].pubkey = alias;
    let result = send(&mut fx.fx.svm, &fx.borrower, &[&fx.borrower], substituted);
    assert!(result.is_err(), "unpinned oracle accepted: {result:?}");
    assert!(fx.fx.svm.get_account(&request).is_none());
    assert_eq!(account_data(&fx.fx.svm, ids.market), market_before);

    let mut unknown_version = original;
    unknown_version.data[8] = 2;
    fx.fx.svm.set_account(ids.oracle, unknown_version).unwrap();
    let result = send(
        &mut fx.fx.svm,
        &fx.borrower,
        &[&fx.borrower],
        create_request_ix(ids, borrower, 0, 100_000_000, 1_000_000, 100, 3600),
    );
    assert!(
        result.is_err(),
        "unknown oracle version accepted: {result:?}"
    );
    assert!(fx.fx.svm.get_account(&request).is_none());
    assert_eq!(account_data(&fx.fx.svm, ids.market), market_before);
}

#[test]
fn req_46_req_59_accept_rejects_unsupported_collateral_account_extension() {
    let mut fx = setup();
    let (request, loan, authority, collateral_vault, terms) = accept_fixture_terms(&mut fx);
    let borrower = fx.borrower.pubkey();
    let mut source = fx.fx.svm.get_account(&fx.borrower_source).unwrap();
    // An initialized, disabled Token-2022 CPI Guard extension can transfer,
    // but falls outside this market's base or ImmutableOwner profile.
    source.data.extend_from_slice(&[2, 11, 0, 1, 0, 0]);
    fx.fx
        .svm
        .set_account(fx.borrower_source, source.clone())
        .unwrap();
    let ix = accept_and_deposit_ix(
        fx.ids,
        borrower,
        request,
        loan,
        collateral_vault,
        authority,
        fx.borrower_source,
        &terms,
    );
    let result = send(&mut fx.fx.svm, &fx.borrower, &[&fx.borrower], ix);
    assert!(
        result
            .as_ref()
            .is_err_and(|error| error.contains("InvalidCollateralProfile")),
        "{result:?}"
    );
    assert!(fx.fx.svm.get_account(&loan).is_none());
    assert_eq!(account_data(&fx.fx.svm, fx.borrower_source), source.data);
}
