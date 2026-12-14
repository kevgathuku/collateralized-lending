mod common;

use collateralized_lending::TermsV1;
use common::{loans::*, market::*};
use solana_signer::Signer;

#[test]
fn req_27_req_28_req_29_req_36_req_38_req_39_req_45_req_46_req_47_req_50_req_51_req_56_req_57_req_59_req_60_origination_sequence(
) {
    const Q: u64 = 100_000_000;
    const DONATION: u64 = 7;
    const P: u64 = 5_625_000_000;
    let seeds: Vec<u64> = match std::env::var("LENDING_FUZZ_SEED") {
        Ok(seed) => vec![seed.parse().expect("u64 seed")],
        Err(_) => (1..=24).collect(),
    };
    let mut coverage = [false; 5];
    for seed in &seeds {
        let mut rng = *seed;
        let mut f = setup();
        let ids = f.ids;
        let borrower = f.borrower.pubkey();
        let lender = f.lender.pubkey();
        let terms = TermsV1 {
            version: 1,
            collateral_amount: Q,
            principal: P,
            term_rate_bps: 100,
            interest: P / 100,
            fee_bps: 50,
            fee: P / 200,
            duration_seconds: 3600,
            repayment_total: P + P / 100 + P / 200,
        };
        let borrower_ata = ata_address(&borrower, &ids.usdc_mint, &CLASSIC_TOKEN_PROGRAM);
        let collateral_ata = ata_address(&borrower, &ids.collateral_mint, &TOKEN_2022_PROGRAM);
        let operator = f.fx.bootstrap.insecure_clone();
        let replacement = create_mint(&mut f.fx.svm, &operator, TOKEN_2022_PROGRAM, 6);
        let mut next_id = 0;
        let mut state = 0;
        for step in 0..96 {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
            let action = ((rng >> 32) % 5) as usize;
            let bad = (rng >> 40) % 4;
            let fresh = bad != 3;
            let (request, _) = request_pda(ids.market, next_id - u64::from(state != 0));
            let (loan, _, authority, _, collateral, _, debt, _, receipt, _) = loan_pdas(request);
            let receipt_ata = ata_address(&lender, &receipt, &CLASSIC_TOKEN_PROGRAM);
            let keys = [
                ids.market,
                ids.oracle,
                request,
                loan,
                collateral,
                debt,
                receipt,
                receipt_ata,
                f.borrower_source,
                f.lender_source,
                borrower_ata,
                collateral_ata,
            ];
            let snapshot = |svm: &_| keys.map(|key| svm_account_data(svm, key));
            let before = snapshot(&f.fx.svm);
            let initial_time = read_oracle(&f.fx.svm, ids.oracle).unwrap().published_at;
            let mut clock = read_clock(&f.fx.svm);
            clock.unix_timestamp = initial_time + if fresh { step } else { 301 };
            set_clock(&mut f.fx.svm, &clock);
            let mut expected = terms;
            if bad == 1 {
                expected.fee += 1;
            }
            let (signer, mut ix, succeeds) = match action {
                0 => (
                    &f.borrower,
                    create_request_ix(
                        ids,
                        borrower,
                        next_id - u64::from(state != 0),
                        if bad == 1 { 1_000_000_000_001 } else { Q },
                        P,
                        100,
                        3600,
                    ),
                    state == 0 && bad == 0,
                ),
                1 => (
                    &f.borrower,
                    accept_and_deposit_ix(
                        ids,
                        borrower,
                        request,
                        loan,
                        collateral,
                        authority,
                        f.borrower_source,
                        &expected,
                    ),
                    state == 1 && bad == 0,
                ),
                2 => (
                    &f.lender,
                    fund_loan_ix(
                        ids,
                        lender,
                        request,
                        loan,
                        collateral,
                        authority,
                        debt,
                        f.lender_source,
                        receipt,
                        receipt_ata,
                        &expected,
                    ),
                    state == 2 && bad == 0,
                ),
                3 => (
                    &f.borrower,
                    draw_down_ix(
                        ids,
                        borrower,
                        loan,
                        collateral,
                        debt,
                        authority,
                        if bad == 2 {
                            f.lender_source
                        } else {
                            borrower_ata
                        },
                        &expected,
                    ),
                    state == 3 && bad == 0,
                ),
                _ => (
                    &f.borrower,
                    close_request_ix(
                        ids.market,
                        borrower,
                        request,
                        (state >= 2).then_some(loan),
                        (state >= 2).then_some(collateral),
                        (state >= 2).then_some(authority),
                        (state >= 2).then_some(collateral_ata),
                        ids.collateral_mint,
                    ),
                    state == 1 || state == 2,
                ),
            };
            if bad == 2 {
                match action {
                    0 => ix.accounts[4].pubkey = replacement,
                    1 => ix.accounts[8].pubkey = replacement,
                    2 => ix.accounts[10].pubkey = TOKEN_2022_PROGRAM,
                    _ => {}
                }
            }
            let result = send(&mut f.fx.svm, signer, &[signer], ix);
            let trace = format!(
                "LENDING_FUZZ_SEED={seed} step={step} state={state} action={action} case={bad}"
            );
            assert_eq!(result.is_ok(), succeeds, "{trace}: {result:?}");
            if succeeds {
                coverage[action] = true;
                match action {
                    0 => {
                        next_id += 1;
                        state = 1;
                    }
                    1 => state = 2,
                    2 => state = 3,
                    3 => state = 4,
                    _ => state = 5,
                }
            } else {
                assert_eq!(snapshot(&f.fx.svm), before, "{trace}");
            }
            assert_eq!(
                read_market(&f.fx.svm, ids.market).unwrap().request_seq,
                next_id,
                "{trace}"
            );
            if let Some(record) = read_loan(&f.fx.svm, loan) {
                assert_eq!(record.terms, terms, "{trace}");
                assert_eq!(
                    record.state,
                    match state {
                        2 => LoanStateBytes::Accepted,
                        3 => LoanStateBytes::Funded,
                        4 => LoanStateBytes::Active,
                        5 => LoanStateBytes::Cancelled,
                        _ => panic!("{trace}: unexpected loan"),
                    },
                    "{trace}"
                );
                assert_eq!(
                    record.original_lender,
                    (state == 3 || state == 4).then_some(lender),
                    "{trace}"
                );
                assert_eq!(
                    token_balance(&f.fx.svm, &collateral),
                    if state == 5 {
                        DONATION
                    } else {
                        Q + if action == 1 && succeeds { 0 } else { DONATION }
                    },
                    "{trace}"
                );
                if state >= 3 && state != 5 {
                    assert_eq!(
                        token_balance(&f.fx.svm, &debt),
                        if state == 4 {
                            DONATION
                        } else {
                            P + if action == 2 && succeeds { 0 } else { DONATION }
                        },
                        "{trace}"
                    );
                    assert_eq!(token_balance(&f.fx.svm, &receipt_ata), 1, "{trace}");
                }
                if state == 4 {
                    assert_eq!(token_balance(&f.fx.svm, &borrower_ata), P, "{trace}");
                    assert_eq!(
                        record.maturity,
                        record.drawn_at.map(|time| time + 3600),
                        "{trace}"
                    );
                }
            }
            // The operator injects unsolicited tokens between instructions.
            if succeeds && action == 1 {
                mint_to(
                    &mut f.fx.svm,
                    &operator,
                    &ids.collateral_mint,
                    &collateral,
                    &operator,
                    DONATION,
                    TOKEN_2022_PROGRAM,
                );
            }
            if succeeds && action == 2 {
                mint_to(
                    &mut f.fx.svm,
                    &operator,
                    &ids.usdc_mint,
                    &debt,
                    &operator,
                    DONATION,
                    CLASSIC_TOKEN_PROGRAM,
                );
            }
        }
    }
    if seeds.len() > 1 {
        assert!(coverage.into_iter().all(|seen| seen), "{coverage:?}");
    }
}

fn svm_account_data(svm: &litesvm::LiteSVM, key: Pubkey) -> Option<Vec<u8>> {
    svm.get_account(&key).map(|account| account.data)
}
