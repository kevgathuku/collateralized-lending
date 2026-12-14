//! Requirement-named sequence fuzzing for Market config and TestOracle rules.
//! Per-step assertions cover unauthorized writes (REQ-23), bootstrap-once
//! (REQ-22), state preservation (REQ-29), market/oracle links (REQ-44),
//! treasury pinning (REQ-49), publisher-gated observations (REQ-53),
//! request-seq stability (REQ-60) and mutable-field atomicity (REQ-61).
//! Oracle-age staleness is example-tested; its sequence coverage arrives
//! with loan-lifecycle fuzzing.
mod common;

use common::market::*;
use solana_keypair::Keypair;
use solana_signer::Signer;

fn next(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed
}

#[test]
fn req_22_req_23_req_29_req_44_req_49_req_53_req_60_req_61_market_sequence_checks_rules_each_step()
{
    let seeds: Vec<u64> = match std::env::var("LENDING_FUZZ_SEED") {
        Ok(seed) => vec![seed.parse().expect("LENDING_FUZZ_SEED must be a u64")],
        Err(_) => (1..=32).collect(),
    };
    for seed in seeds {
        let mut rng = seed;
        let mut saw_ok = false;
        let mut saw_reject = false;
        let mut fx = boot();
        let ids = fx.ids();
        let admin = fx.bootstrap.insecure_clone();
        let init = send(
            &mut fx.svm,
            &admin,
            &[&admin],
            init_market_ix(ids, admin.pubkey(), InitLimits::default()),
        );
        assert!(init.is_ok(), "seed={seed}: bootstrap failed {init:?}");
        let immutable_mints = [
            account_data(&fx.svm, fx.collateral_mint),
            account_data(&fx.svm, fx.usdc_mint),
            account_data(&fx.svm, fx.collateral_reserve),
            account_data(&fx.svm, fx.usdc_reserve),
        ];

        for step in 0..64 {
            let trace =
                format!("REQ-29 seed={seed} step={step}; replay with LENDING_FUZZ_SEED={seed}");
            let before_market_bytes = account_data(&fx.svm, fx.market);
            let before_oracle_bytes = account_data(&fx.svm, fx.oracle);
            let before_market = read_market(&fx.svm, fx.market).unwrap();
            let before_oracle = read_oracle(&fx.svm, fx.oracle).unwrap();
            let actor_is_admin = next(&mut rng).is_multiple_of(2);
            let attacker = Keypair::new();
            let actor = if actor_is_admin {
                admin.insecure_clone()
            } else {
                attacker.insecure_clone()
            };
            let action = next(&mut rng) % 4;
            let should_succeed;
            let result = match action {
                0 => {
                    let valid = next(&mut rng).is_multiple_of(2);
                    let fee = if valid {
                        (next(&mut rng) % (MAX_FEE_BPS as u64 + 1)) as u16
                    } else {
                        MAX_FEE_BPS + 1
                    };
                    let ltv = if valid {
                        (next(&mut rng) % 10_001) as u16
                    } else {
                        10_001
                    };
                    let buffer = (next(&mut rng) % 10_001) as u16;
                    let paused = next(&mut rng).is_multiple_of(2);
                    should_succeed = actor_is_admin && valid;
                    send(
                        &mut fx.svm,
                        &admin,
                        &[&admin, &actor],
                        set_market_params_ix(fx.market, actor.pubkey(), fee, ltv, buffer, paused),
                    )
                }
                1 => {
                    let paused = next(&mut rng).is_multiple_of(2);
                    should_succeed = actor_is_admin;
                    send(
                        &mut fx.svm,
                        &admin,
                        &[&admin, &actor],
                        set_paused_ix(fx.market, actor.pubkey(), paused),
                    )
                }
                2 => {
                    let valid = next(&mut rng).is_multiple_of(2);
                    let price = if valid {
                        1 + next(&mut rng) % MAX_PRICE
                    } else if next(&mut rng).is_multiple_of(2) {
                        0
                    } else {
                        MAX_PRICE + 1
                    };
                    let max_confidence = price / 100;
                    let confidence = if valid {
                        if max_confidence == 0 {
                            0
                        } else {
                            next(&mut rng) % (max_confidence + 1)
                        }
                    } else if price > 0 {
                        max_confidence.saturating_add(1)
                    } else {
                        0
                    };
                    should_succeed = actor_is_admin && valid;
                    send(
                        &mut fx.svm,
                        &admin,
                        &[&admin, &actor],
                        refresh_oracle_ix(fx.market, fx.oracle, actor.pubkey(), price, confidence),
                    )
                }
                _ => {
                    should_succeed = false;
                    send(
                        &mut fx.svm,
                        &admin,
                        &[&admin],
                        init_market_ix(ids, admin.pubkey(), InitLimits::default()),
                    )
                }
            };

            assert_eq!(result.is_ok(), should_succeed, "{trace}: {result:?}");
            saw_ok = saw_ok || result.is_ok();
            saw_reject = saw_reject || result.is_err();
            let after_market_bytes = account_data(&fx.svm, fx.market);
            let after_oracle_bytes = account_data(&fx.svm, fx.oracle);
            let after_market = read_market(&fx.svm, fx.market).unwrap();
            let after_oracle = read_oracle(&fx.svm, fx.oracle).unwrap();

            if !should_succeed {
                assert_eq!(
                    after_market_bytes, before_market_bytes,
                    "market mutated after rejection: {trace}"
                );
                assert_eq!(
                    after_oracle_bytes, before_oracle_bytes,
                    "oracle mutated after rejection: {trace}"
                );
            } else if action == 0 || action == 1 {
                let mut expected = before_market.clone();
                if action == 0 {
                    // Random inputs are committed; per-field checks below prove
                    // no pinned field moved without duplicating the RNG draws.
                    expected.fee_bps = after_market.fee_bps;
                    expected.max_ltv_bps = after_market.max_ltv_bps;
                    expected.volatility_buffer_bps = after_market.volatility_buffer_bps;
                    expected.paused = after_market.paused;
                } else {
                    expected.paused = after_market.paused;
                }
                assert_eq!(
                    after_market, expected,
                    "config write changed pinned data: {trace}"
                );
                assert_eq!(
                    after_oracle, before_oracle,
                    "config write changed oracle: {trace}"
                );
            } else if action == 2 {
                assert_eq!(
                    after_market, before_market,
                    "oracle write changed market: {trace}"
                );
                assert_eq!(
                    after_oracle.market, before_oracle.market,
                    "oracle market link changed: {trace}"
                );
                assert_eq!(
                    after_oracle.publisher, before_oracle.publisher,
                    "oracle publisher changed: {trace}"
                );
                assert_eq!(
                    after_oracle.rent_payer, before_oracle.rent_payer,
                    "oracle rent payer changed: {trace}"
                );
                assert!(
                    after_oracle.has_observation,
                    "oracle lost its observation: {trace}"
                );
                assert!(
                    after_oracle.price_units > 0 && after_oracle.price_units <= MAX_PRICE,
                    "bad price {trace}"
                );
                assert!(
                    (after_oracle.confidence_units as u128) * 10_000
                        <= (after_oracle.price_units as u128) * 100,
                    "confidence above 100 bps {trace}"
                );
                let now = read_clock(&fx.svm);
                assert_eq!(
                    after_oracle.published_at, now.unix_timestamp,
                    "publisher time is not chain time: {trace}"
                );
            }

            assert_eq!(after_market.schema_version, 1, "{trace}");
            assert_eq!(after_market.market_id, MARKET_ID, "{trace}");
            assert_eq!(after_market.request_seq, 0, "{trace}");
            assert_eq!(after_market.admin, admin.pubkey(), "{trace}");
            assert_eq!(after_market.oracle_publisher, admin.pubkey(), "{trace}");
            assert_eq!(after_market.mock_issuer, admin.pubkey(), "{trace}");
            assert_eq!(after_market.treasury_wallet, admin.pubkey(), "{trace}");
            assert_eq!(after_market.oracle, ids.oracle, "{trace}");
            assert_eq!(after_market.swap_program, test_swap::ID, "{trace}");
            assert_eq!(after_market.venue, ids.venue, "{trace}");
            assert_eq!(after_market.collateral_decimals, DECIMALS, "{trace}");
            assert_eq!(after_market.usdc_decimals, DECIMALS, "{trace}");
            assert_eq!(
                after_market.oracle_max_age_seconds, MAX_ORACLE_AGE,
                "{trace}"
            );
            assert_eq!(
                after_market.max_confidence_bps, MAX_CONFIDENCE_BPS,
                "{trace}"
            );
            assert_eq!(after_market.max_price_units, MAX_PRICE_UNITS, "{trace}");
            assert_eq!(
                after_market.min_proceeds_bps, LIQUIDATION_RATIO_BPS,
                "{trace}"
            );
            assert_eq!(
                after_market.funding_window_seconds, FUNDING_WINDOW,
                "{trace}"
            );
            assert_eq!(
                after_market.drawdown_window_seconds, DRAWDOWN_WINDOW,
                "{trace}"
            );
            assert!(
                after_market.fee_bps <= after_market.limits.max_fee_bps,
                "{trace}"
            );
            assert!(after_market.max_ltv_bps <= 10_000, "{trace}");
            assert!(after_market.volatility_buffer_bps <= 10_000, "{trace}");
            assert_eq!(
                immutable_mints,
                [
                    account_data(&fx.svm, fx.collateral_mint),
                    account_data(&fx.svm, fx.usdc_mint),
                    account_data(&fx.svm, fx.collateral_reserve),
                    account_data(&fx.svm, fx.usdc_reserve),
                ],
                "token account changed during config/oracle sequence: {trace}"
            );
        }
        assert!(
            saw_ok && saw_reject,
            "seed={seed} must exercise both accepted and rejected actions"
        );
    }
}
