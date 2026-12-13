//! Requirement-named examples for financial math and TermsV1 quoting.
//! Covers REQ-13, REQ-14, REQ-18/51, REQ-50, REQ-52. Rule sequence/fuzz
//! coverage lives in test_financial_fuzz.rs.
mod common;

use collateralized_lending::financial::*;

use common::financial::*;

#[test]
fn req_13_values_recorded_collateral_with_flooring_at_each_stage() {
    // Spec example: 100 SPCX @ 125 USDC.
    // raw = floor(100_000_000 * 125_000_000 / 1e6) = 12_500_000_000.
    assert_eq!(raw_value(100_000_000, 125_000_000).unwrap(), 12_500_000_000);
    // buffered = floor(12_500_000_000 * 9000 / 10000) = 11_250_000_000.
    assert_eq!(
        buffered_value(12_500_000_000, 1_000).unwrap(),
        11_250_000_000
    );
    // ltv = floor(11_250_000_000 * 5000 / 10000) = 5_625_000_000.
    assert_eq!(ltv_limit(11_250_000_000, 5_000).unwrap(), 5_625_000_000);
    assert_eq!(eligible_limit(5_625_000_000, MAX_PRINCIPAL), 5_625_000_000);

    // Flooring at each stage: Q * X not divisible by the 1e6 scale floors.
    assert_eq!(raw_value(1, 1).unwrap(), 0);
    assert_eq!(raw_value(1_000_001, 1_000_001).unwrap(), 1_000_002);
    // Buffer stage floors independently: floor(9999 * 9000 / 10000) = 8999.
    assert_eq!(buffered_value(9_999, 1_000).unwrap(), 8_999);
    // LTV stage floors independently: floor(9999 * 5000 / 10000) = 4999.
    assert_eq!(ltv_limit(9_999, 5_000).unwrap(), 4_999);

    // Donation-independent Q input: valuation is a pure function of the
    // recorded quantity passed in; a donated surplus never enters.
    let recorded = raw_value(100_000_000, 125_000_000).unwrap();
    let with_donation = raw_value(100_000_000 + 50_000_000, 125_000_000).unwrap();
    assert_ne!(recorded, with_donation);
    assert_eq!(recorded, 12_500_000_000);
}

#[test]
fn req_14_rejects_principal_above_current_ltv_or_market_cap_without_resizing() {
    let bounds = full_bounds();
    // At most 5,625 USDC is eligible for the spec example.
    let ok = quote_terms(
        &bounds,
        100_000_000,
        5_625_000_000,
        125_000_000,
        1_000,
        5_000,
        100,
        50,
        3_600,
    )
    .unwrap();
    assert_eq!(ok.principal, 5_625_000_000);

    // One base unit above the LTV limit fails instead of resizing.
    assert_eq!(
        code_of(quote_terms(
            &bounds,
            100_000_000,
            5_625_000_001,
            125_000_000,
            1_000,
            5_000,
            100,
            50,
            3_600,
        )),
        Some(CODE_LTV_EXCEEDED)
    );

    // A tighter market cap binds before the LTV limit does.
    let capped = QuoteBounds {
        max_principal: 2_000_000_000,
        ..full_bounds()
    };
    assert_eq!(
        code_of(quote_terms(
            &capped,
            100_000_000,
            2_000_000_001,
            125_000_000,
            1_000,
            5_000,
            100,
            50,
            3_600,
        )),
        Some(CODE_LTV_EXCEEDED)
    );
    // Exactly at the cap is still accepted.
    assert!(quote_terms(
        &capped,
        100_000_000,
        2_000_000_000,
        125_000_000,
        1_000,
        5_000,
        100,
        50,
        3_600,
    )
    .is_ok());
}

#[test]
fn req_51_calculates_whole_term_interest_fee_and_repayment_with_flooring() {
    // Spec: 100 USDC at 100 bps interest and 50 bps fee owes 101.5 USDC.
    assert_eq!(whole_term_interest(100_000_000, 100).unwrap(), 1_000_000);
    assert_eq!(protocol_fee(100_000_000, 50).unwrap(), 500_000);
    assert_eq!(
        repayment_total(100_000_000, 1_000_000, 500_000).unwrap(),
        101_500_000
    );

    // Whole-term interest ignores time: same inputs, same outputs.
    assert_eq!(whole_term_interest(100_000_000, 100).unwrap(), 1_000_000);

    // Each stage floors: floor(9999 * 100 / 10000) = 99, not 100.
    assert_eq!(whole_term_interest(9_999, 100).unwrap(), 99);
    assert_eq!(protocol_fee(9_999, 50).unwrap(), 49);

    // Zero rate is permitted and yields zero.
    assert_eq!(whole_term_interest(100_000_000, 0).unwrap(), 0);
    assert_eq!(protocol_fee(100_000_000, 0).unwrap(), 0);

    // End-to-end quote carries interest/fee/repayment consistently.
    let t = spec_quote().unwrap();
    assert_eq!(t.interest, 56_250_000);
    assert_eq!(t.fee, 28_125_000);
    assert_eq!(t.repayment_total, 5_625_000_000 + 56_250_000 + 28_125_000);
}

#[test]
fn req_51_rejects_checked_math_overflow() {
    // Q * X overflows u64 staging: rejected, never wrapped.
    assert_eq!(
        code_of(raw_value(u64::MAX, u64::MAX)),
        Some(CODE_ARITHMETIC)
    );
    // Single-stage products cannot overflow u64 given u16 rates: the checked
    // staging provably succeeds at the extremes instead of failing spuriously.
    assert_eq!(whole_term_interest(u64::MAX, 10_000).unwrap(), u64::MAX);
    assert_eq!(
        protocol_fee(u64::MAX, 1_000).unwrap(),
        ((u64::MAX as u128) * 1_000 / 10_000) as u64
    );
    // P + interest + fee overflow is rejected.
    assert_eq!(
        code_of(repayment_total(u64::MAX, 1, 0)),
        Some(CODE_ARITHMETIC)
    );
    assert_eq!(
        code_of(repayment_total(u64::MAX, u64::MAX, u64::MAX)),
        Some(CODE_ARITHMETIC)
    );
    // Buffer/LTV stages can only shrink their input, so only the sum can
    // still overflow here.
}

#[test]
fn req_50_enforces_amount_duration_and_rate_bounds_at_edges() {
    let bounds = full_bounds();
    let good = || {
        quote_terms(
            &bounds,
            100_000_000,
            5_625_000_000,
            125_000_000,
            1_000,
            5_000,
            100,
            50,
            3_600,
        )
    };
    assert!(good().is_ok());

    // Collateral: zero rejected, cap inclusive, cap+1 rejected.
    assert_eq!(
        code_of(quote_terms(
            &bounds,
            0,
            5_625_000_000,
            125_000_000,
            1_000,
            5_000,
            100,
            50,
            3_600
        )),
        Some(CODE_INVALID_AMOUNT)
    );
    assert!(quote_terms(
        &bounds,
        MAX_COLLATERAL,
        MAX_PRINCIPAL,
        1_000_000_000_000,
        1_000,
        5_000,
        0,
        0,
        60
    )
    .is_ok());
    assert_eq!(
        code_of(quote_terms(
            &bounds,
            MAX_COLLATERAL + 1,
            1_000_000,
            1,
            0,
            0,
            0,
            0,
            60
        )),
        Some(CODE_INVALID_AMOUNT)
    );

    // Principal: below minimum rejected, minimum inclusive.
    assert_eq!(
        code_of(quote_terms(
            &bounds,
            100_000_000,
            MIN_PRINCIPAL - 1,
            125_000_000,
            1_000,
            5_000,
            100,
            50,
            3_600
        )),
        Some(CODE_INVALID_AMOUNT)
    );

    // Duration: 59 rejected, 60 and 604800 accepted, 604801 rejected.
    for (secs, expect_ok) in [(59, false), (60, true), (604_800, true), (604_801, false)] {
        let small = quote_terms(
            &bounds, 1_000_000, 1_000_000, 1_000_000, 0, 10_000, 0, 0, secs,
        );
        assert_eq!(small.is_ok(), expect_ok, "duration {secs}");
        if !expect_ok {
            assert_eq!(code_of(small), Some(CODE_INVALID_DURATION));
        }
    }

    // Term rate: zero permitted, 10000 permitted, 10001 rejected.
    assert!(quote_terms(&bounds, 1_000_000, 1_000_000, 1_000_000, 0, 10_000, 0, 0, 60).is_ok());
    assert!(
        quote_terms(&bounds, 1_000_000, 1_000_000, 1_000_000, 0, 10_000, 10_000, 0, 60).is_ok()
    );
    assert_eq!(
        code_of(quote_terms(
            &bounds, 1_000_000, 1_000_000, 1_000_000, 0, 10_000, 10_001, 0, 60
        )),
        Some(CODE_INVALID_RATE)
    );

    // Fee above the 1000 bps maximum is rejected.
    assert_eq!(
        code_of(quote_terms(
            &bounds, 1_000_000, 1_000_000, 1_000_000, 0, 10_000, 0, 1_001, 60
        )),
        Some(CODE_INVALID_AMOUNT)
    );

    // Buffer/LTV above 10000 bps are rejected.
    assert_eq!(
        code_of(quote_terms(
            &bounds, 1_000_000, 1_000_000, 1_000_000, 0, 10_001, 0, 0, 60
        )),
        Some(CODE_INVALID_AMOUNT)
    );
    assert_eq!(
        code_of(quote_terms(
            &bounds, 1_000_000, 1_000_000, 1_000_000, 10_001, 10_000, 0, 0, 60
        )),
        Some(CODE_INVALID_AMOUNT)
    );

    // Zero price is rejected.
    assert_eq!(
        code_of(quote_terms(
            &bounds, 1_000_000, 1_000_000, 0, 0, 10_000, 0, 0, 60
        )),
        Some(CODE_INVALID_AMOUNT)
    );
}

#[test]
fn req_50_configured_bounds_bind_tighter_markets() {
    let tight = tight_bounds();
    // Configured minimum principal binds: profile-valid 1.5M is rejected.
    assert_eq!(
        code_of(quote_terms(
            &tight, 10_000_000, 1_500_000, 1_000_000, 0, 10_000, 0, 0, 3_600
        )),
        Some(CODE_INVALID_AMOUNT)
    );
    assert!(quote_terms(&tight, 10_000_000, 2_000_000, 1_000_000, 0, 10_000, 0, 0, 3_600).is_ok());

    // Configured duration window binds: profile-valid 60s and 7d are rejected.
    assert_eq!(
        code_of(quote_terms(
            &tight, 10_000_000, 2_000_000, 1_000_000, 0, 10_000, 0, 0, 60
        )),
        Some(CODE_INVALID_DURATION)
    );
    assert_eq!(
        code_of(quote_terms(
            &tight, 10_000_000, 2_000_000, 1_000_000, 0, 10_000, 0, 0, 604_800
        )),
        Some(CODE_INVALID_DURATION)
    );

    // Configured term-rate maximum binds: profile-valid 6000 bps is rejected.
    assert_eq!(
        code_of(quote_terms(
            &tight, 10_000_000, 2_000_000, 1_000_000, 0, 10_000, 6_000, 0, 3_600
        )),
        Some(CODE_INVALID_RATE)
    );

    // Loosened bounds passed to the quote are rejected, never applied.
    let loose = QuoteBounds {
        max_principal: MAX_PRINCIPAL + 1,
        ..full_bounds()
    };
    assert_eq!(
        code_of(quote_terms(
            &loose, 1_000_000, 1_000_000, 1_000_000, 0, 10_000, 0, 0, 60
        )),
        Some(CODE_INVALID_CONFIG)
    );
}

#[test]
fn req_50_init_limits_may_only_tighten_within_profile() {
    // Full devnet profile passes.
    assert!(validate_init_limits(
        60,
        604_800,
        1_000_000,
        10_000_000_000,
        1_000_000_000_000,
        10_000,
        1_000
    )
    .is_ok());
    // Tighter limits (narrower ranges, smaller caps) pass.
    assert!(validate_init_limits(
        120,
        86_400,
        2_000_000,
        5_000_000_000,
        500_000_000_000,
        5_000,
        100
    )
    .is_ok());

    // Loosened bounds fail: duration min below 60, duration max above 7d.
    assert_eq!(
        code_of(validate_init_limits(
            59,
            604_800,
            1_000_000,
            10_000_000_000,
            1_000_000_000_000,
            10_000,
            1_000
        )),
        Some(CODE_INVALID_CONFIG)
    );
    assert_eq!(
        code_of(validate_init_limits(
            60,
            604_801,
            1_000_000,
            10_000_000_000,
            1_000_000_000_000,
            10_000,
            1_000
        )),
        Some(CODE_INVALID_CONFIG)
    );
    // Principal min below 1e6, principal max above 1e10.
    assert_eq!(
        code_of(validate_init_limits(
            60,
            604_800,
            999_999,
            10_000_000_000,
            1_000_000_000_000,
            10_000,
            1_000
        )),
        Some(CODE_INVALID_CONFIG)
    );
    assert_eq!(
        code_of(validate_init_limits(
            60,
            604_800,
            1_000_000,
            10_000_000_001,
            1_000_000_000_000,
            10_000,
            1_000
        )),
        Some(CODE_INVALID_CONFIG)
    );
    // Collateral cap above profile, rate/fee maxima above profile.
    assert_eq!(
        code_of(validate_init_limits(
            60,
            604_800,
            1_000_000,
            10_000_000_000,
            1_000_000_000_001,
            10_000,
            1_000
        )),
        Some(CODE_INVALID_CONFIG)
    );
    assert_eq!(
        code_of(validate_init_limits(
            60,
            604_800,
            1_000_000,
            10_000_000_000,
            1_000_000_000_000,
            10_001,
            1_000
        )),
        Some(CODE_INVALID_CONFIG)
    );
    assert_eq!(
        code_of(validate_init_limits(
            60,
            604_800,
            1_000_000,
            10_000_000_000,
            1_000_000_000_000,
            10_000,
            1_001
        )),
        Some(CODE_INVALID_CONFIG)
    );
    // Unordered or empty ranges fail.
    assert_eq!(
        code_of(validate_init_limits(
            3_600,
            60,
            1_000_000,
            10_000_000_000,
            1_000_000_000_000,
            10_000,
            1_000
        )),
        Some(CODE_INVALID_CONFIG)
    );
    assert_eq!(
        code_of(validate_init_limits(
            0,
            0,
            1_000_000,
            10_000_000_000,
            1_000_000_000_000,
            10_000,
            1_000
        )),
        Some(CODE_INVALID_CONFIG)
    );
}

#[test]
fn req_52_compares_every_expected_terms_v1_field() {
    let actual = spec_quote().unwrap();
    // Identical terms match.
    assert_terms_match(&actual, &actual).unwrap();

    // Mutating any single field is a mismatch (stale or tampered expectation).
    let mut mutated = actual;
    mutated.version = 2;
    assert_eq!(
        code_of(assert_terms_match(&mutated, &actual)),
        Some(CODE_TERMS_MISMATCH)
    );
    let mut mutated = actual;
    mutated.collateral_amount += 1;
    assert_eq!(
        code_of(assert_terms_match(&mutated, &actual)),
        Some(CODE_TERMS_MISMATCH)
    );
    let mut mutated = actual;
    mutated.principal += 1;
    assert_eq!(
        code_of(assert_terms_match(&mutated, &actual)),
        Some(CODE_TERMS_MISMATCH)
    );
    let mut mutated = actual;
    mutated.term_rate_bps += 1;
    assert_eq!(
        code_of(assert_terms_match(&mutated, &actual)),
        Some(CODE_TERMS_MISMATCH)
    );
    let mut mutated = actual;
    mutated.interest += 1;
    assert_eq!(
        code_of(assert_terms_match(&mutated, &actual)),
        Some(CODE_TERMS_MISMATCH)
    );
    let mut mutated = actual;
    mutated.fee_bps += 1;
    assert_eq!(
        code_of(assert_terms_match(&mutated, &actual)),
        Some(CODE_TERMS_MISMATCH)
    );
    let mut mutated = actual;
    mutated.fee += 1;
    assert_eq!(
        code_of(assert_terms_match(&mutated, &actual)),
        Some(CODE_TERMS_MISMATCH)
    );
    let mut mutated = actual;
    mutated.duration_seconds += 1;
    assert_eq!(
        code_of(assert_terms_match(&mutated, &actual)),
        Some(CODE_TERMS_MISMATCH)
    );
    let mut mutated = actual;
    mutated.repayment_total += 1;
    assert_eq!(
        code_of(assert_terms_match(&mutated, &actual)),
        Some(CODE_TERMS_MISMATCH)
    );

    // Stale expectation: fee changed after the quote, recomputed terms differ.
    let bounds = full_bounds();
    let stale = quote_terms(
        &bounds,
        100_000_000,
        5_625_000_000,
        125_000_000,
        1_000,
        5_000,
        100,
        50,
        3_600,
    )
    .unwrap();
    let current = quote_terms(
        &bounds,
        100_000_000,
        5_625_000_000,
        125_000_000,
        1_000,
        5_000,
        100,
        100,
        3_600,
    )
    .unwrap();
    assert_eq!(
        code_of(assert_terms_match(&stale, &current)),
        Some(CODE_TERMS_MISMATCH)
    );
}
