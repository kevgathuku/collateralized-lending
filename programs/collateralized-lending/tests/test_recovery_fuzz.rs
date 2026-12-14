mod common;

use common::{
    loans::LoanStateBytes::*,
    recovery::{AccountSubstitution, RecoveryAction::*, RecoveryActor::*, *},
};

#[test]
fn req_27_req_29_req_36_req_38_req_39_req_40_req_41_req_43_req_44_req_45_req_46_req_47_req_49_req_51_req_57_req_59_recovery_sequence(
) {
    let seeds: Vec<u64> = match std::env::var("LENDING_FUZZ_SEED") {
        Ok(seed) => vec![seed.parse().unwrap()],
        Err(_) => (1..=24).collect(),
    };
    let mut exercised = [false; 5];
    for seed in &seeds {
        let mut random_state = *seed;
        for initial in [Funded, Active, Liquidated] {
            let mut fixture = RecoveryFixture::new(initial, FEE);
            if seed % 2 == 0 {
                fixture.transfer_receipt_to_borrower();
            }
            let mut expected_loan = fixture.state();
            let mut balances = fixture.balances();
            for step in 0..96 {
                random_state = random_state
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1);
                let action_index = ((random_state >> 32) % 5) as usize;
                let action = [Refund, Repay, ClaimRepay, ClaimProceeds, ClaimSurplus][action_index];
                let actor = [Borrower, Lender, Outsider][((random_state >> 38) % 3) as usize];
                let deadline_offset = ((random_state >> 44) % 3) as i64 - 1;
                let substitution = if (random_state >> 48) & 1 == 0 {
                    AccountSubstitution::None
                } else {
                    use AccountSubstitution::*;
                    [
                        None,
                        Destination,
                        UsdcVault,
                        UsdcProgram,
                        VaultAuthority,
                        UsdcMint,
                        CollateralVaultOrMarket,
                    ][((random_state >> 50) % 7) as usize]
                };
                let authorized = match action {
                    Refund => actor != Outsider,
                    Repay | ClaimSurplus => actor == Borrower,
                    ClaimRepay | ClaimProceeds => actor == Lender,
                };
                let eligible = match action {
                    Refund => expected_loan.state == Funded && deadline_offset >= 0,
                    Repay => expected_loan.state == Active && deadline_offset <= 0,
                    ClaimRepay => expected_loan.state == Repaid && !expected_loan.lender_resolved,
                    ClaimProceeds => {
                        expected_loan.state == Liquidated && !expected_loan.lender_resolved
                    }
                    ClaimSurplus => {
                        expected_loan.state == Liquidated && !expected_loan.surplus_resolved
                    }
                };
                let before = fixture.snapshot();
                let result = fixture.attempt(action, actor, deadline_offset, substitution);
                let success = authorized && eligible && substitution == AccountSubstitution::None;
                let trace = format!("LENDING_FUZZ_SEED={seed}, initial={initial:?}, step={step}, action={action:?}, actor={actor:?}, deadline_offset={deadline_offset}, substitution={substitution:?}");
                assert_eq!(result.is_ok(), success, "{trace}: {result:?}");
                if success {
                    exercised[action_index] = true;
                    match action {
                        Refund => {
                            expected_loan.state = Refunded;
                            expected_loan.collateral_resolved = true;
                            balances.collateral_vault -= COLLATERAL_AMOUNT;
                            balances.usdc_vault -= PRINCIPAL;
                            balances.borrower_collateral += COLLATERAL_AMOUNT;
                            balances.lender_usdc += PRINCIPAL;
                        }
                        Repay => {
                            expected_loan.state = Repaid;
                            expected_loan.collateral_resolved = true;
                            expected_loan.lender_entitlement = LENDER_ALLOCATION;
                            expected_loan.lender_resolved = false;
                            expected_loan.fee_paid = FEE;
                            balances.collateral_vault -= COLLATERAL_AMOUNT;
                            balances.usdc_vault += LENDER_ALLOCATION;
                            balances.borrower_usdc -= LENDER_ALLOCATION + FEE;
                            balances.borrower_collateral += COLLATERAL_AMOUNT;
                            balances.treasury_usdc += FEE;
                        }
                        ClaimRepay | ClaimProceeds => {
                            expected_loan.lender_resolved = true;
                            balances.usdc_vault -= LENDER_ALLOCATION;
                            balances.lender_usdc += LENDER_ALLOCATION;
                        }
                        ClaimSurplus => {
                            expected_loan.surplus_resolved = true;
                            balances.usdc_vault -= BORROWER_SURPLUS;
                            balances.borrower_usdc += BORROWER_SURPLUS;
                        }
                    }
                    if matches!(expected_loan.state, Repaid | Liquidated)
                        && expected_loan.lender_resolved
                        && expected_loan.surplus_resolved
                    {
                        expected_loan.state = Settled;
                    }
                    assert_eq!(
                        fixture.snapshot().other_accounts,
                        before.other_accounts,
                        "{trace}"
                    );
                } else {
                    assert_eq!(fixture.snapshot(), before, "{trace}");
                }
                assert_eq!(fixture.state(), expected_loan, "{trace}");
                assert_eq!(fixture.balances(), balances, "{trace}");
            }
        }
    }
    if seeds.len() > 1 {
        assert!(exercised.into_iter().all(|seen| seen), "{exercised:?}");
    }
}
