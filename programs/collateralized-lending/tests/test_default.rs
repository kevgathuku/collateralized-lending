mod common;

use common::{default::*, loans::*, market::*, recovery::*};
use solana_keypair::Keypair;
use solana_signer::Signer;

use LoanStateBytes::*;
use RecoveryActor::*;

#[test]
fn req_27_req_44_req_54_settlement_rejects_unknown_account_versions() {
    let mut fx = RecoveryFixture::new(Active, FEE);
    time(&mut fx, 1);
    let mark_ix = mark(&fx, fx.admin.pubkey());
    execute(&mut fx, Outsider, mark_ix).unwrap();
    inventory(&mut fx, SALE);
    price(&mut fx, ORACLE_PRICE, ORACLE_PRICE);
    for address in [fx.ids.market, fx.ids.oracle, fx.loan, fx.ids.venue] {
        let original = fx.svm.get_account(&address).unwrap();
        let mut unknown = original.clone();
        unknown.data[8] = 2;
        fx.svm.set_account(address, unknown).unwrap();
        let before = snapshot(&fx);
        let ix = settle(&fx, fx.lender.pubkey(), 0);
        assert!(
            execute(&mut fx, Lender, ix).is_err(),
            "accepted unknown version at {address}"
        );
        assert_eq!(snapshot(&fx), before);
        fx.svm.set_account(address, original).unwrap();
    }
}

#[test]
fn req_20_req_40_permissionless_default_uses_strict_maturity_without_tokens_or_oracle() {
    let mut fx = RecoveryFixture::new(Active, FEE);
    let caller = Keypair::new();
    fund(&mut fx.svm, &caller);
    let mark_ix = mark(&fx, caller.pubkey());
    time(&mut fx, 0);
    let before = snapshot(&fx);
    let error = send(&mut fx.svm, &caller, &[&caller], mark_ix.clone()).unwrap_err();
    assert!(error.contains("LoanNotMatured"), "{error}");
    assert_eq!(snapshot(&fx), before);

    time(&mut fx, 1);
    let balances = fx.balances();
    send(&mut fx.svm, &caller, &[&caller], mark_ix.clone()).unwrap();
    assert_eq!(fx.state().state, Defaulted);
    assert_eq!(fx.balances(), balances);
    let before = snapshot(&fx);
    let error = send(&mut fx.svm, &caller, &[&caller], mark_ix).unwrap_err();
    assert!(error.contains("InvalidState"), "{error}");
    assert_eq!(snapshot(&fx), before);
}

#[test]
fn req_27_req_29_req_45_req_47_req_49_req_54_req_55_real_swap_rejects_bad_routes_and_retries_atomic_cpi_failures(
) {
    let mut fx = RecoveryFixture::new(Active, FEE);
    time(&mut fx, 1);
    let mark_ix = mark(&fx, fx.admin.pubkey());
    execute(&mut fx, Outsider, mark_ix).unwrap();
    price(&mut fx, ORACLE_PRICE, FLOOR / 100 - 1);
    let sale = settle(&fx, fx.lender.pubkey(), 0);
    reject(&mut fx, Lender, sale.clone(), "InsufficientProceeds");
    price(&mut fx, ORACLE_PRICE, FLOOR / 100);
    let higher = settle(&fx, fx.lender.pubkey(), FLOOR + 1);
    reject(&mut fx, Lender, higher, "InsufficientProceeds");
    reject(&mut fx, Lender, sale.clone(), "InsufficientReserves");
    inventory(&mut fx, SALE);
    time(&mut fx, 302);
    reject(&mut fx, Lender, sale.clone(), "OracleStale");
    time(&mut fx, 301);

    let wrong_signer = settle(&fx, fx.borrower.pubkey(), 0);
    reject(&mut fx, Borrower, wrong_signer, "Unauthorized");
    for (index, replacement) in [
        (3, fx.lender_usdc_source),
        (9, fx.ids.market),
        (10, fx.borrower_collateral_source),
        (13, CLASSIC_TOKEN_PROGRAM),
        (14, fx.ids.market),
        (15, fx.vault_authority),
        (16, fx.collateral_vault),
        (17, fx.usdc_vault),
        (18, fx.borrower.pubkey()),
        (19, fx.borrower_usdc_ata),
    ] {
        let mut wrong = sale.clone();
        wrong.accounts[index].pubkey = replacement;
        reject(&mut fx, Lender, wrong, "");
    }

    // The second leg of the swap fails after the collateral CPI.
    let reserve = fx.ids.usdc_reserve;
    frozen(&mut fx, reserve, true);
    reject(&mut fx, Lender, sale.clone(), "frozen");
    frozen(&mut fx, reserve, false);

    // The fee transfer fails after both swap legs succeeded.
    let treasury = fx.treasury_usdc_ata;
    let token_account = fx.svm.get_account(&fx.borrower_usdc_ata).unwrap();
    let mut fee_destination = token_account;
    fee_destination.data[32..64].copy_from_slice(fx.treasury.as_ref());
    fee_destination.data[64..72].fill(0);
    fx.svm.set_account(treasury, fee_destination).unwrap();
    frozen(&mut fx, treasury, true);
    reject(&mut fx, Lender, sale.clone(), "frozen");
    frozen(&mut fx, treasury, false);

    execute(&mut fx, Lender, sale.clone()).unwrap();
    assert_eq!(fx.state().sale_proceeds, FLOOR);
    assert_eq!(fx.state().fee_paid, FEE);
    assert_eq!(fx.balances().collateral_vault, VAULT_DONATION);
    assert_eq!(fx.balances().usdc_vault, FLOOR - FEE + VAULT_DONATION);
    assert_eq!(
        token_balance(&fx.svm, &fx.ids.collateral_reserve),
        COLLATERAL_AMOUNT
    );
    assert_eq!(token_balance(&fx.svm, &reserve), SALE - FLOOR);
    reject(&mut fx, Lender, sale, "InvalidState");
}

#[test]
fn req_26_req_30_req_31_req_43_req_63_waterfall_records_actual_proceeds_and_independent_claims() {
    for (venue_price, borrower_first) in [
        (0, false),
        (50_000_000, false),
        (56_500_000, false),
        (56_850_000, false),
        (ORACLE_PRICE, false),
        (ORACLE_PRICE, true),
    ] {
        let mut fx = RecoveryFixture::new(Active, FEE);
        let receipt = fx.transfer_receipt_to_borrower();
        let mark_ix = mark(&fx, fx.admin.pubkey());
        time(&mut fx, 1);
        execute(&mut fx, Outsider, mark_ix).unwrap();
        // Exercise the rounding-to-zero branch with one recorded base unit.
        // The large remaining vault balance must still be treated as a gift.
        if venue_price == 0 {
            use anchor_lang::AnchorSerialize;
            let mut record = fx.state();
            record.terms.collateral_amount = 1;
            let mut account = fx.svm.get_account(&fx.loan).unwrap();
            record.serialize(&mut &mut account.data[8..]).unwrap();
            fx.svm.set_account(fx.loan, account).unwrap();
        }
        price(&mut fx, 1, venue_price);
        inventory(&mut fx, SALE);
        let sale = settle(&fx, fx.lender.pubkey(), 0);
        execute(&mut fx, Lender, sale).unwrap();

        let proceeds = venue_price * 100;
        let principal_paid = proceeds.min(PRINCIPAL);
        let interest_paid = (proceeds - principal_paid).min(INTEREST);
        let lender_due = principal_paid + interest_paid;
        let fee = (proceeds - lender_due).min(FEE);
        let surplus = proceeds - lender_due - fee;
        let record = fx.state();
        assert_eq!(record.sale_proceeds, proceeds);
        assert_eq!(record.principal_loss, PRINCIPAL - principal_paid);
        assert_eq!(record.interest_loss, INTEREST - interest_paid);
        assert_eq!(record.lender_entitlement, lender_due);
        assert_eq!(record.surplus, surplus);
        assert_eq!(record.fee_paid, fee);
        assert_eq!(record.lender_resolved, lender_due == 0);
        assert_eq!(record.surplus_resolved, surplus == 0);
        assert!(record.fee_resolved && record.collateral_resolved);
        assert_eq!(fx.balances().treasury_usdc, fee);
        assert_eq!(fx.balances().usdc_vault, proceeds - fee + VAULT_DONATION);
        assert_eq!(token_balance(&fx.svm, &receipt), 1);

        if lender_due > 0 {
            let close_ix = close(&fx, fx.admin.pubkey());
            reject(&mut fx, Outsider, close_ix.clone(), "InvalidState");
            fx.reject(
                RecoveryAction::ClaimProceeds,
                Borrower,
                9999,
                AccountSubstitution::None,
                "Unauthorized",
            );
            let mut claims = vec![(RecoveryAction::ClaimProceeds, Lender, lender_due)];
            if surplus > 0 {
                claims.push((RecoveryAction::ClaimSurplus, Borrower, surplus));
            }
            if borrower_first {
                claims.reverse();
            }
            for (action, claimant, due) in claims {
                let before = fx.balances().usdc_vault;
                fx.attempt(action, claimant, 9999, AccountSubstitution::None)
                    .unwrap();
                assert_eq!(fx.balances().usdc_vault, before - due);
                if fx.state().state == Liquidated {
                    reject(&mut fx, Outsider, close_ix.clone(), "InvalidState");
                }
            }
        }
        assert_eq!(fx.state().state, Settled);
        assert_eq!(fx.balances().usdc_vault, VAULT_DONATION);
        let balances = fx.balances();
        let close_ix = close(&fx, fx.admin.pubkey());
        execute(&mut fx, Outsider, close_ix).unwrap();
        assert_eq!(
            fx.balances().borrower_usdc,
            balances.borrower_usdc + VAULT_DONATION
        );
        assert_eq!(fx.balances().borrower_collateral, balances.collateral_vault);
        assert_eq!(token_balance(&fx.svm, &receipt), 1);
    }
}

#[test]
fn req_42_req_48_req_57_req_58_req_60_permissionless_cleanup_sweeps_gifts_and_returns_each_rent() {
    let mut fx = RecoveryFixture::new(Funded, FEE);
    fx.attempt(RecoveryAction::Refund, Lender, 0, AccountSubstitution::None)
        .unwrap();
    let borrower = fx.borrower.pubkey();
    let lender = fx.lender.pubkey();
    let request = request(&fx);
    let receipt_account = fx.transfer_receipt_to_borrower();
    let receipt = fx.svm.get_account(&receipt_account);
    let receipt_mint = fx.svm.get_account(&fx.receipt);
    let market = fx.svm.get_account(&fx.ids.market);
    let feed = fx.svm.get_account(&fx.ids.oracle);
    let borrower_before = fx.svm.get_balance(&borrower).unwrap();
    let lender_before = fx.svm.get_balance(&lender).unwrap();
    let borrower_rent: u64 = [request, fx.loan, fx.collateral_vault]
        .iter()
        .map(|key| fx.svm.get_balance(key).unwrap())
        .sum();
    let lender_rent = fx.svm.get_balance(&fx.usdc_vault).unwrap();
    let cleanup = close(&fx, fx.admin.pubkey());
    let mut wrong_rent = cleanup.clone();
    wrong_rent.accounts[19].pubkey = borrower;
    reject(&mut fx, Outsider, wrong_rent, "InvalidAccount");
    let mut missing_vault = cleanup.clone();
    missing_vault.accounts.truncate(15);
    reject(&mut fx, Outsider, missing_vault, "InvalidAccount");
    let mut wrong_destination = cleanup.clone();
    wrong_destination.accounts[18].pubkey = fx.lender_usdc_ata;
    reject(&mut fx, Outsider, wrong_destination, "InvalidDestination");
    let usdc = fx.usdc_vault;
    frozen(&mut fx, usdc, true);
    reject(&mut fx, Outsider, cleanup.clone(), "frozen");
    frozen(&mut fx, usdc, false);

    execute(&mut fx, Outsider, cleanup.clone()).unwrap();
    for key in [request, fx.loan, fx.collateral_vault, fx.usdc_vault] {
        assert!(fx.svm.get_account(&key).is_none());
    }
    assert_eq!(
        fx.svm.get_balance(&borrower),
        Some(borrower_before + borrower_rent)
    );
    assert_eq!(
        fx.svm.get_balance(&lender),
        Some(lender_before + lender_rent)
    );
    assert_eq!(fx.balances().borrower_usdc, VAULT_DONATION);
    assert_eq!(
        fx.balances().borrower_collateral,
        COLLATERAL_AMOUNT + VAULT_DONATION
    );
    assert_eq!(fx.svm.get_account(&receipt_account), receipt);
    assert_eq!(fx.svm.get_account(&fx.receipt), receipt_mint);
    assert_eq!(fx.svm.get_account(&fx.ids.market), market);
    assert_eq!(fx.svm.get_account(&fx.ids.oracle), feed);
    reject(&mut fx, Outsider, cleanup, "");
}

#[test]
fn req_42_req_58_close_cancelled_drafts_and_unfunded_loans_without_usdc_vaults() {
    let mut fx = RecoveryFixture::new(Accepted, FEE);
    let borrower = fx.borrower.pubkey();
    let request = request(&fx);
    let cancel = close_request_ix(
        fx.ids.market,
        borrower,
        request,
        Some(fx.loan),
        Some(fx.collateral_vault),
        Some(fx.vault_authority),
        Some(fx.borrower_collateral_ata),
        fx.ids.collateral_mint,
    );
    execute(&mut fx, Borrower, cancel).unwrap();
    let close_ix = close(&fx, fx.admin.pubkey());
    execute(&mut fx, Outsider, close_ix).unwrap();
    assert_eq!(
        fx.balances().borrower_collateral,
        COLLATERAL_AMOUNT + VAULT_DONATION
    );
    assert!(fx.svm.get_account(&fx.loan).is_none());

    let mut fx = setup();
    let borrower = fx.borrower.pubkey();
    let market = fx.ids.market;
    let collateral_mint = fx.ids.collateral_mint;
    let request = request_pda(market, 0).0;
    let svm = &mut fx.fx.svm;
    let create = create_request_ix(fx.ids, borrower, 0, COLLATERAL_AMOUNT, PRINCIPAL, 100, 3600);
    send(svm, &fx.borrower, &[&fx.borrower], create.clone()).unwrap();
    let outsider = &fx.lender;
    let close_ix = close_draft(market, request, borrower, outsider.pubkey());
    assert!(send(svm, outsider, &[outsider], close_ix.clone())
        .unwrap_err()
        .contains("InvalidState"));
    let cancel = close_request_ix(
        market,
        borrower,
        request,
        None,
        None,
        None,
        None,
        collateral_mint,
    );
    send(svm, &fx.borrower, &[&fx.borrower], cancel).unwrap();
    let before = svm.get_balance(&borrower).unwrap();
    let rent = svm.get_balance(&request).unwrap();
    send(svm, outsider, &[outsider], close_ix).unwrap();
    assert!(svm.get_account(&request).is_none());
    assert_eq!(svm.get_balance(&borrower), Some(before + rent));
    assert!(send(svm, &fx.borrower, &[&fx.borrower], create)
        .unwrap_err()
        .contains("RequestIdMismatch"));
    assert_eq!(read_market(svm, market).unwrap().request_seq, 1);
}
