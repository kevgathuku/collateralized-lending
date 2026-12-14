mod common;

use common::{
    default::*,
    loans::{read_loan, token_balance, LoanStateBytes::*},
    market::read_market,
    recovery::{AccountSubstitution, RecoveryAction::*, RecoveryActor::*, *},
};
use solana_signer::Signer;

#[test]
fn req_27_req_29_req_36_req_40_req_41_req_42_req_43_req_45_req_46_req_47_req_49_req_51_req_54_req_55_req_57_req_59_req_60_fuzz_default_and_close_sequences(
) {
    let seeds: Vec<u64> = match std::env::var("LENDING_FUZZ_SEED") {
        Ok(seed) => vec![seed.parse().expect("LENDING_FUZZ_SEED must be a u64")],
        Err(_) => (1..=24).collect(),
    };
    let mut coverage = [false; 6];
    for seed in &seeds {
        let mut rng = *seed;
        let mut next = |range| {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
            (rng >> 32) % range
        };
        let mut fx = RecoveryFixture::new(Active, FEE);
        let receipt = fx.transfer_receipt_to_borrower();
        let initial_borrower_usdc = fx.balances().borrower_usdc;
        let venue_price = if seed % 2 == 0 {
            ORACLE_PRICE
        } else {
            50_000_000
        };
        let oracle_price = if seed % 2 == 0 {
            ORACLE_PRICE
        } else {
            40_000_000
        };
        let proceeds = COLLATERAL_AMOUNT * venue_price / 1_000_000;
        let floor = (COLLATERAL_AMOUNT * oracle_price / 1_000_000) * 9500 / 10000;
        let lender_due = proceeds.min(LENDER_ALLOCATION);
        let fee = (proceeds - lender_due).min(FEE);
        let surplus = proceeds - lender_due - fee;
        inventory(&mut fx, SALE);
        time(&mut fx, 1);
        price(&mut fx, oracle_price, venue_price);
        let terms = fx.state().terms;
        let market = fx.svm.get_account(&fx.ids.market);
        let oracle = fx.svm.get_account(&fx.ids.oracle);
        let borrower_rent: u64 = [request(&fx), fx.loan, fx.collateral_vault]
            .iter()
            .map(|key| fx.svm.get_balance(key).unwrap())
            .sum();
        let lender_rent = fx.svm.get_balance(&fx.usdc_vault).unwrap();
        let mut lifecycle = Some(Active);
        let mut lender_paid = false;
        let mut surplus_paid = false;
        let mut sold = false;
        let mut repaid = false;

        for step in 0..96 {
            let action = next(6) as usize;
            let bad_account = next(4);
            let caller_is_lender = next(4) != 0;
            let offset = [0, 1, 301, 302][next(4) as usize];
            let minimum = [0, floor, proceeds, proceeds + 1][next(4) as usize];
            let context = format!("LENDING_FUZZ_SEED={seed} step={step} state={lifecycle:?} action={action} bad_account={bad_account} lender={caller_is_lender} time={offset} minimum={minimum}");
            time(&mut fx, offset);
            let before = snapshot(&fx);
            let result;
            let should_succeed = match action {
                0 => {
                    let mut ix = mark(&fx, fx.admin.pubkey());
                    if bad_account == 0 {
                        ix.accounts[1].pubkey = fx.ids.oracle;
                    }
                    result = execute(&mut fx, Outsider, ix);
                    let ok = lifecycle == Some(Active) && offset > 0 && bad_account != 0;
                    if ok {
                        lifecycle = Some(Defaulted);
                    }
                    ok
                }
                1 => {
                    let actor = if caller_is_lender { Lender } else { Borrower };
                    let caller = if caller_is_lender {
                        fx.lender.pubkey()
                    } else {
                        fx.borrower.pubkey()
                    };
                    let mut ix = settle(&fx, caller, minimum);
                    match bad_account {
                        0 => {
                            let (index, key) = [
                                (3, fx.lender_usdc_source),
                                (9, fx.ids.market),
                                (10, fx.borrower_collateral_source),
                                (14, fx.ids.market),
                                (16, fx.collateral_vault),
                                (17, fx.usdc_vault),
                                (19, fx.borrower_usdc_ata),
                            ][step % 7];
                            ix.accounts[index].pubkey = key;
                        }
                        1 => ix.accounts[5].pubkey = fx.ids.collateral_mint,
                        _ => {}
                    }
                    result = execute(&mut fx, actor, ix);
                    let ok = lifecycle == Some(Defaulted)
                        && caller_is_lender
                        && bad_account > 1
                        && (0..=300).contains(&(offset - 1))
                        && proceeds >= minimum.max(floor);
                    if ok {
                        lifecycle = Some(Liquidated);
                        sold = true;
                    }
                    ok
                }
                2 | 3 => {
                    let (claim, actor, pending) = if action == 2 {
                        (
                            if repaid { ClaimRepay } else { ClaimProceeds },
                            Lender,
                            !lender_paid,
                        )
                    } else {
                        (ClaimSurplus, Borrower, !surplus_paid && surplus > 0)
                    };
                    let expected_state =
                        lifecycle == Some(Liquidated) || (action == 2 && lifecycle == Some(Repaid));
                    let signer = if caller_is_lender { actor } else { Outsider };
                    let substitution = if bad_account == 0 {
                        AccountSubstitution::Destination
                    } else {
                        AccountSubstitution::None
                    };
                    result = fx.attempt(claim, signer, offset, substitution);
                    let ok = expected_state && caller_is_lender && bad_account != 0 && pending;
                    if ok {
                        lender_paid |= action == 2;
                        surplus_paid |= action == 3;
                        if lender_paid && (repaid || surplus == 0 || surplus_paid) {
                            lifecycle = Some(Settled);
                        }
                    }
                    ok
                }
                4 => {
                    let borrower = fx.borrower.pubkey();
                    let lender = fx.lender.pubkey();
                    let borrower_before = fx.svm.get_balance(&borrower).unwrap();
                    let lender_before = fx.svm.get_balance(&lender).unwrap();
                    let mut ix = close(&fx, fx.admin.pubkey());
                    if bad_account == 0 && ix.accounts.len() > 19 {
                        let (index, key) = [
                            (12, fx.ids.usdc_mint),
                            (13, fx.borrower_collateral_source),
                            (18, fx.lender_usdc_source),
                            (19, fx.admin.pubkey()),
                        ][step % 4];
                        ix.accounts[index].pubkey = key;
                    }
                    result = execute(&mut fx, Outsider, ix);
                    let ok = lifecycle == Some(Settled) && bad_account != 0;
                    if ok {
                        lifecycle = None;
                    }
                    assert_eq!(
                        fx.svm.get_balance(&borrower),
                        Some(borrower_before + if ok { borrower_rent } else { 0 }),
                        "{context}"
                    );
                    assert_eq!(
                        fx.svm.get_balance(&lender),
                        Some(lender_before + if ok { lender_rent } else { 0 }),
                        "{context}"
                    );
                    ok
                }
                _ => {
                    result = fx.attempt(
                        Repay,
                        if caller_is_lender { Borrower } else { Lender },
                        offset,
                        if bad_account == 0 {
                            AccountSubstitution::UsdcVault
                        } else {
                            AccountSubstitution::None
                        },
                    );
                    let ok = lifecycle == Some(Active)
                        && offset == 0
                        && caller_is_lender
                        && bad_account != 0;
                    if ok {
                        lifecycle = Some(Repaid);
                        repaid = true;
                    }
                    ok
                }
            };
            assert_eq!(result.is_ok(), should_succeed, "{context}: {result:?}");
            coverage[action] |= should_succeed;
            if !should_succeed {
                assert_eq!(snapshot(&fx), before, "{context}");
            }
            let record = read_loan(&fx.svm, fx.loan);
            assert_eq!(
                record.as_ref().map(|record| record.state),
                lifecycle,
                "{context}"
            );
            assert_eq!(
                fx.svm.get_account(&request(&fx)).is_some(),
                lifecycle.is_some(),
                "{context}"
            );
            let balance = fx.balances();
            let swept = lifecycle.is_none();
            let lender_allocation = if repaid {
                LENDER_ALLOCATION
            } else if sold {
                lender_due
            } else {
                0
            };
            let treasury = if repaid {
                FEE
            } else if sold {
                fee
            } else {
                0
            };
            let borrower_allocation = if sold && surplus_paid { surplus } else { 0 };
            let lender_payout = if lender_paid { lender_allocation } else { 0 };
            assert_eq!(balance.treasury_usdc, treasury, "{context}");
            assert_eq!(balance.lender_usdc, lender_payout, "{context}");
            assert_eq!(
                balance.borrower_usdc,
                if repaid {
                    0
                } else {
                    initial_borrower_usdc + borrower_allocation
                } + if swept { VAULT_DONATION } else { 0 },
                "{context}"
            );
            assert_eq!(
                balance.borrower_collateral,
                if repaid { COLLATERAL_AMOUNT } else { 0 } + if swept { VAULT_DONATION } else { 0 },
                "{context}"
            );
            assert_eq!(
                balance.usdc_vault,
                if swept {
                    0
                } else {
                    VAULT_DONATION + lender_allocation - lender_payout
                        + if sold {
                            surplus - borrower_allocation
                        } else {
                            0
                        }
                },
                "{context}"
            );
            assert_eq!(
                balance.collateral_vault,
                if swept {
                    0
                } else if sold || repaid {
                    VAULT_DONATION
                } else {
                    COLLATERAL_AMOUNT + VAULT_DONATION
                },
                "{context}"
            );
            assert_eq!(
                token_balance(&fx.svm, &fx.ids.collateral_reserve),
                if sold { COLLATERAL_AMOUNT } else { 0 },
                "{context}"
            );
            assert_eq!(
                token_balance(&fx.svm, &fx.ids.usdc_reserve),
                SALE - if sold { proceeds } else { 0 },
                "{context}"
            );
            assert_eq!(token_balance(&fx.svm, &receipt), 1, "{context}");
            assert_eq!(
                read_market(&fx.svm, fx.ids.market).unwrap().request_seq,
                1,
                "{context}"
            );
            assert_eq!(fx.svm.get_account(&fx.ids.market), market, "{context}");
            assert_eq!(fx.svm.get_account(&fx.ids.oracle), oracle, "{context}");
            for vault in [fx.collateral_vault, fx.usdc_vault] {
                assert_eq!(fx.svm.get_account(&vault).is_none(), swept, "{context}");
            }
            if let Some(record) = record {
                assert_eq!(record.terms, terms, "{context}");
                assert_eq!(
                    record.sale_proceeds,
                    if sold { proceeds } else { 0 },
                    "{context}"
                );
                assert_eq!(record.lender_entitlement, lender_allocation, "{context}");
                assert_eq!(record.surplus, if sold { surplus } else { 0 }, "{context}");
                let expected_principal_loss = if sold {
                    PRINCIPAL - proceeds.min(PRINCIPAL)
                } else {
                    0
                };
                let expected_interest_loss = if sold {
                    INTEREST - (lender_due - proceeds.min(PRINCIPAL))
                } else {
                    0
                };
                assert_eq!(record.principal_loss, expected_principal_loss, "{context}");
                assert_eq!(record.interest_loss, expected_interest_loss, "{context}");
                if sold || repaid {
                    assert_eq!(record.fee_paid, treasury, "{context}");
                    assert!(
                        record.fee_resolved && record.collateral_resolved,
                        "{context}"
                    );
                    assert_eq!(record.lender_resolved, lender_paid, "{context}");
                    assert_eq!(
                        record.surplus_resolved,
                        repaid || surplus == 0 || surplus_paid,
                        "{context}"
                    );
                }
            }
        }
    }
    if seeds.len() > 1 {
        assert!(
            coverage.into_iter().all(|hit| hit),
            "successful action coverage {coverage:?}"
        );
    }
}
