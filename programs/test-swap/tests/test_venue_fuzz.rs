//! Requirement-named sequence coverage for Rule requirements
//! REQ-28/29/51: randomized instruction sequences over set_price and swap.
//! REQ-46 substitution cases live in example tests; the sequence pins
//! the venue's canonical programs at boot and never swaps them.
//! Every attempted instruction checks its invariant, including failures, and
//! rejected instructions leave venue state and all token balances unchanged.
//! Failing seeds reproduce via LENDING_FUZZ_SEED=<n>.
mod common;

use common::venue::*;
use solana_signer::Signer;

fn next_rng(seed: &mut u64) -> u64 {
    *seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *seed
}

#[test]
fn req_28_req_29_req_51_venue_sequence_checks_rules_each_step() {
    let seeds: Vec<u64> = match std::env::var("LENDING_FUZZ_SEED") {
        Ok(s) => vec![s.parse().expect("LENDING_FUZZ_SEED must be a u64")],
        Err(_) => (1..=32).collect(),
    };
    let check_coverage = seeds.len() > 1;
    let mut saw_ok_swap = false;
    let mut saw_reject = false;

    for seed in seeds {
        let mut rng = seed;
        let fx = boot();
        let Fixture {
            mut svm,
            payer: payer_key,
            operator: operator_key,
            user: user_key,
            spcx_mint: spcx,
            usdc_mint: usdc,
        } = fx;
        let (operator, _payer, user) =
            (operator_key.pubkey(), payer_key.pubkey(), user_key.pubkey());

        let venue_id = 1000 + (seed % 1000);
        let (venue, authority, cr, ur) = init_funded_venue(
            &mut svm,
            &payer_key,
            &operator_key,
            spcx,
            usdc,
            venue_id,
            1_000_000_000_000,
            1_000_000_000_000,
        );
        let src = create_token_account(&mut svm, &payer_key, &spcx, &user, TOKEN_2022);
        let dst = create_token_account(&mut svm, &payer_key, &usdc, &user, CLASSIC_TOKEN);
        mint_to(
            &mut svm,
            &payer_key,
            &spcx,
            &src,
            &operator_key,
            10_000_000_000,
            TOKEN_2022,
        );
        let total_spcx = token_balance(&svm, &src) + token_balance(&svm, &cr);
        let total_usdc = token_balance(&svm, &dst) + token_balance(&svm, &ur);

        for step in 0..48 {
            let ctx =
                format!("REQ-29 seed={seed} step={step}; replay with LENDING_FUZZ_SEED={seed}");
            let price_before = read_venue(&svm, &venue).price_units;
            let balances_before = (
                token_balance(&svm, &src),
                token_balance(&svm, &dst),
                token_balance(&svm, &cr),
                token_balance(&svm, &ur),
            );

            if next_rng(&mut rng).is_multiple_of(3) {
                // set_price with a possibly unauthorized signer / out-of-range value.
                let by_operator = next_rng(&mut rng).is_multiple_of(2);
                let price = match next_rng(&mut rng) % 4 {
                    0 => next_rng(&mut rng) % 1_000_000_000_001,
                    1 => 1_000_000_000_001 + next_rng(&mut rng) % 1_000_000,
                    2 => u64::MAX,
                    _ => next_rng(&mut rng),
                };
                let (signer_pk, signer_key) = if by_operator {
                    (operator, operator_key.insecure_clone())
                } else {
                    (user, user_key.insecure_clone())
                };
                let r = send(
                    &mut svm,
                    &[&payer_key, &signer_key],
                    set_price_ix(&signer_pk, &venue, price),
                );
                if by_operator && price <= 1_000_000_000_000 {
                    assert!(r.is_ok(), "valid set_price rejected {ctx}: {r:?}");
                    assert_eq!(read_venue(&svm, &venue).price_units, price, "{ctx}");
                } else {
                    assert!(r.is_err(), "invalid set_price accepted {ctx}");
                    saw_reject = true;
                    assert_eq!(read_venue(&svm, &venue).price_units, price_before, "{ctx}");
                }
            } else {
                // swap with possibly excessive minimum, units, or swapped reserves.
                let units = match next_rng(&mut rng) % 4 {
                    0 => 1 + next_rng(&mut rng) % 10_000_000,
                    1 => u64::MAX,
                    2 => 0,
                    _ => next_rng(&mut rng),
                };
                let minimum = match next_rng(&mut rng) % 3 {
                    0 => 0,
                    1 => u64::MAX,
                    _ => next_rng(&mut rng) % 1_000_000_000,
                };
                let (use_cr, use_ur) = if next_rng(&mut rng).is_multiple_of(8) {
                    (ur, cr)
                } else {
                    (cr, ur)
                };
                let u = user_key.insecure_clone();
                let r = send(
                    &mut svm,
                    &[&payer_key, &u],
                    swap_ix(
                        &user, &venue, &authority, &src, &dst, &use_cr, &use_ur, &spcx, &usdc,
                        units, minimum,
                    ),
                );
                if r.is_ok() {
                    saw_ok_swap = true;
                    let price = read_venue(&svm, &venue).price_units;
                    let expected = ((units as u128) * (price as u128) / 1_000_000) as u64;
                    let (s_src, s_dst, s_cr, s_ur) = balances_before;
                    assert_eq!(token_balance(&svm, &src), s_src - units, "{ctx}");
                    assert_eq!(token_balance(&svm, &dst), s_dst + expected, "{ctx}");
                    assert_eq!(token_balance(&svm, &cr), s_cr + units, "{ctx}");
                    assert_eq!(token_balance(&svm, &ur), s_ur - expected, "{ctx}");
                } else {
                    saw_reject = true;
                    assert_eq!(
                        (
                            token_balance(&svm, &src),
                            token_balance(&svm, &dst),
                            token_balance(&svm, &cr),
                            token_balance(&svm, &ur),
                        ),
                        balances_before,
                        "balances moved on failed swap {ctx}"
                    );
                    assert_eq!(read_venue(&svm, &venue).price_units, price_before, "{ctx}");
                }
            }

            // Conservation across every attempted instruction (no mint/burn here).
            assert_eq!(
                token_balance(&svm, &src) + token_balance(&svm, &cr),
                total_spcx,
                "SPCX conservation {ctx}"
            );
            assert_eq!(
                token_balance(&svm, &dst) + token_balance(&svm, &ur),
                total_usdc,
                "USDC conservation {ctx}"
            );
        }
    }

    if check_coverage {
        assert!(
            saw_ok_swap && saw_reject,
            "sequence must cover swap success and rejects"
        );
    }
}
