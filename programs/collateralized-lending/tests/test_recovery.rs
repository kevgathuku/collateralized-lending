mod common;

use common::{
    loans::LoanStateBytes::*,
    recovery::{RecoveryAction::*, RecoveryActor::*, *},
};

use anchor_lang::AnchorSerialize;
use common::market::{send, CLASSIC_TOKEN_PROGRAM};
use solana_signer::Signer;

#[test]
fn req_25_req_48_refund_at_deadline_by_either_party_creates_fixed_recipient_atas() {
    for (actor_index, actor) in [Borrower, Lender].into_iter().enumerate() {
        let mut fixture = RecoveryFixture::new(Funded, FEE);
        fixture.reject(
            Refund,
            Outsider,
            0,
            AccountSubstitution::None,
            "Unauthorized",
        );
        fixture.reject(
            Refund,
            actor,
            -1,
            AccountSubstitution::None,
            "DrawdownWindowOpen",
        );
        let signers = [fixture.borrower.pubkey(), fixture.lender.pubkey()];
        let lamports =
            |fixture: &RecoveryFixture| signers.map(|key| fixture.svm.get_balance(&key).unwrap());
        let before = lamports(&fixture);
        fixture
            .attempt(Refund, actor, 0, AccountSubstitution::None)
            .unwrap();
        let after = lamports(&fixture);
        let rent: u64 = [fixture.borrower_collateral_ata, fixture.lender_usdc_ata]
            .into_iter()
            .map(|key| fixture.svm.get_balance(&key).unwrap())
            .sum();
        assert_eq!(before[actor_index] - after[actor_index], rent + 5000);
        assert_eq!(before[1 - actor_index], after[1 - actor_index]);
        assert_eq!(
            fixture.balances(),
            RecoveryBalances {
                collateral_vault: VAULT_DONATION,
                usdc_vault: VAULT_DONATION,
                borrower_usdc: 0,
                borrower_collateral: COLLATERAL_AMOUNT,
                lender_usdc: PRINCIPAL,
                treasury_usdc: 0,
            }
        );
        let loan = fixture.state();
        assert_eq!(loan.state, Refunded);
        assert!(
            loan.lender_resolved
                && loan.surplus_resolved
                && loan.fee_resolved
                && loan.collateral_resolved
        );
        fixture.reject(Refund, actor, 1, AccountSubstitution::None, "InvalidState");
    }
}

#[test]
fn req_18_req_21_req_19_repay_exactly_then_original_lender_claims_without_receipt() {
    for (fee, deadline_offset) in [(FEE, -1), (FEE, 0), (0, 0)] {
        let mut fixture = RecoveryFixture::new(Active, fee);
        fixture.reject(Repay, Lender, 0, AccountSubstitution::None, "Unauthorized");
        fixture.reject(
            Repay,
            Borrower,
            1,
            AccountSubstitution::None,
            "RepaymentExpired",
        );
        let account = fixture.svm.get_account(&fixture.borrower_usdc_ata).unwrap();
        let mut deficient = account.clone();
        deficient.data[64..72].copy_from_slice(&(PRINCIPAL + INTEREST + fee - 1).to_le_bytes());
        fixture
            .svm
            .set_account(fixture.borrower_usdc_ata, deficient)
            .unwrap();
        fixture.reject(
            Repay,
            Borrower,
            deadline_offset,
            AccountSubstitution::None,
            "insufficient funds",
        );
        fixture
            .svm
            .set_account(fixture.borrower_usdc_ata, account)
            .unwrap();
        fixture
            .attempt(Repay, Borrower, deadline_offset, AccountSubstitution::None)
            .unwrap();
        assert_eq!(
            fixture.balances(),
            RecoveryBalances {
                collateral_vault: VAULT_DONATION,
                usdc_vault: VAULT_DONATION + LENDER_ALLOCATION,
                borrower_usdc: 0,
                borrower_collateral: COLLATERAL_AMOUNT,
                lender_usdc: 0,
                treasury_usdc: fee,
            }
        );
        assert_eq!(fixture.state().state, Repaid);
        assert_eq!(fixture.state().lender_entitlement, LENDER_ALLOCATION);
        assert_eq!(fixture.state().fee_paid, fee);
        assert!(!fixture.state().lender_resolved);
        fixture.reject(
            Repay,
            Borrower,
            0,
            AccountSubstitution::None,
            "InvalidState",
        );
        let borrower_receipt_account = fixture.transfer_receipt_to_borrower();
        fixture.reject(
            ClaimRepay,
            Borrower,
            999_999,
            AccountSubstitution::None,
            "Unauthorized",
        );
        let burn = anchor_spl::token::spl_token::instruction::burn(
            &CLASSIC_TOKEN_PROGRAM,
            &borrower_receipt_account,
            &fixture.receipt,
            &fixture.borrower.pubkey(),
            &[],
            1,
        )
        .unwrap();
        send(
            &mut fixture.svm,
            &fixture.borrower,
            &[&fixture.borrower],
            burn,
        )
        .unwrap();
        fixture
            .attempt(ClaimRepay, Lender, 999_999, AccountSubstitution::None)
            .unwrap();
        assert_eq!(fixture.state().state, Settled);
        assert_eq!(
            fixture.balances(),
            RecoveryBalances {
                collateral_vault: VAULT_DONATION,
                usdc_vault: VAULT_DONATION,
                borrower_usdc: 0,
                borrower_collateral: COLLATERAL_AMOUNT,
                lender_usdc: LENDER_ALLOCATION,
                treasury_usdc: fee,
            }
        );
        fixture.reject(
            ClaimRepay,
            Lender,
            999_999,
            AccountSubstitution::None,
            "InvalidState",
        );
    }
}

#[test]
fn req_18_req_49_repay_with_borrower_also_the_treasury() {
    let mut fixture = RecoveryFixture::originate(Active, FEE, true);
    fixture
        .attempt(Repay, Borrower, 0, AccountSubstitution::None)
        .unwrap();
    assert_eq!(
        fixture.balances(),
        RecoveryBalances {
            collateral_vault: VAULT_DONATION,
            usdc_vault: VAULT_DONATION + LENDER_ALLOCATION,
            borrower_usdc: FEE,
            borrower_collateral: COLLATERAL_AMOUNT,
            lender_usdc: 0,
            treasury_usdc: FEE,
        }
    );
    assert_eq!(fixture.state().fee_paid, FEE);
}

#[test]
fn req_26_req_31_claim_liquidation_in_either_order_without_expiry() {
    for order in [[ClaimProceeds, ClaimSurplus], [ClaimSurplus, ClaimProceeds]] {
        let mut fixture = RecoveryFixture::new(Liquidated, FEE);
        fixture.reject(
            ClaimProceeds,
            Borrower,
            999_999,
            AccountSubstitution::None,
            "Unauthorized",
        );
        fixture.reject(
            ClaimSurplus,
            Lender,
            999_999,
            AccountSubstitution::None,
            "Unauthorized",
        );
        for (index, action) in order.into_iter().enumerate() {
            let actor = if action == ClaimProceeds {
                Lender
            } else {
                Borrower
            };
            fixture
                .attempt(action, actor, 999_999, AccountSubstitution::None)
                .unwrap();
            let state = fixture.state();
            assert_eq!(state.state, if index == 0 { Liquidated } else { Settled });
            assert_eq!(state.lender_resolved, index == 1 || action == ClaimProceeds);
            assert_eq!(state.surplus_resolved, index == 1 || action == ClaimSurplus);
            fixture.reject(
                action,
                actor,
                999_999,
                AccountSubstitution::None,
                if index == 0 {
                    "AlreadyClaimed"
                } else {
                    "InvalidState"
                },
            );
        }
        assert_eq!(
            fixture.balances(),
            RecoveryBalances {
                collateral_vault: VAULT_DONATION,
                usdc_vault: VAULT_DONATION,
                borrower_usdc: PRINCIPAL + INTEREST + FEE + BORROWER_SURPLUS,
                borrower_collateral: 0,
                lender_usdc: LENDER_ALLOCATION,
                treasury_usdc: 0,
            }
        );
    }
}

#[test]
fn req_19_req_26_req_29_req_31_claim_dispatch_and_failed_collateral_cpi_rollback() {
    // Execute each claim even if another entry point is missing.
    let mut results = Vec::new();
    for (action, actor) in [
        (ClaimRepay, Lender),
        (ClaimProceeds, Lender),
        (ClaimSurplus, Borrower),
    ] {
        let mut fixture = RecoveryFixture::new(Liquidated, FEE);
        if action == ClaimRepay {
            let mut record = fixture.state();
            record.state = Repaid;
            record.surplus = 0;
            record.surplus_resolved = true;
            record.sale_proceeds = 0;
            let mut account = fixture.svm.get_account(&fixture.loan).unwrap();
            record.serialize(&mut &mut account.data[8..]).unwrap();
            fixture.svm.set_account(fixture.loan, account).unwrap();
        }
        results.push((
            action,
            fixture.attempt(action, actor, 999_999, AccountSubstitution::None),
        ));
    }
    assert!(
        results.iter().all(|(_, result)| result.is_ok()),
        "{results:?}"
    );
    let mut fixture = RecoveryFixture::new(Active, FEE);
    let account = fixture.svm.get_account(&fixture.collateral_vault).unwrap();
    let mut frozen = account.clone();
    frozen.data[108] = 2;
    fixture
        .svm
        .set_account(fixture.collateral_vault, frozen)
        .unwrap();
    fixture.reject(Repay, Borrower, 0, AccountSubstitution::None, "frozen");
    fixture
        .svm
        .set_account(fixture.collateral_vault, account)
        .unwrap();
    fixture
        .attempt(Repay, Borrower, 0, AccountSubstitution::None)
        .unwrap();
}
