//! Requirement-named sequence/property coverage for Rule requirements.
//! REQ-29: every attempted quote/terms operation is checked; rejected calls
//! preserve input state (pure functions: deterministic retry, no poisoned
//! state, later valid calls still succeed). REQ-50/51: generated coverage of
//! bounds and integer-formula invariants. Failing seeds reproduce via
//! LENDING_FUZZ_SEED=<n>.
mod common;

use collateralized_lending::financial::*;

use common::financial::*;

fn pick(pool: &[u64], rng: &mut u64) -> u64 {
    pool[(next_rng(rng) as usize) % pool.len()].wrapping_add(next_rng(rng) % 3)
}

fn pick_bps(pool: &[u16], rng: &mut u64) -> u16 {
    pool[(next_rng(rng) as usize) % pool.len()].wrapping_add((next_rng(rng) % 3) as u16)
}

#[test]
fn req_29_quote_terms_sequence_preserves_state_on_rejection() {
    let seeds: Vec<u64> = match std::env::var("LENDING_FUZZ_SEED") {
        Ok(s) => vec![s.parse().expect("LENDING_FUZZ_SEED must be a u64")],
        Err(_) => (1..=64).collect(),
    };
    let mut saw_ok = false;
    let mut saw_reject = false;
    let check_coverage = seeds.len() > 1;
    for seed in seeds {
        let mut rng = seed;
        // A valid baseline proves rejected calls poison nothing.
        let baseline = spec_quote();
        assert!(baseline.is_ok());
        for step in 0..64 {
            let ctx =
                format!("REQ-29 seed={seed} step={step}; replay with LENDING_FUZZ_SEED={seed}");
            let q = pick(
                &[
                    0,
                    1,
                    999_999,
                    1_000_000,
                    100_000_000,
                    1_000_000_000_000,
                    1_000_000_000_001,
                    u64::MAX,
                ],
                &mut rng,
            );
            let p = pick(
                &[
                    0,
                    999_999,
                    1_000_000,
                    100_000_000,
                    10_000_000_000,
                    10_000_000_001,
                    u64::MAX,
                ],
                &mut rng,
            );
            let x = pick(
                &[
                    0,
                    1,
                    125_000_000,
                    1_000_000_000_000,
                    1_000_000_000_001,
                    u64::MAX,
                ],
                &mut rng,
            );
            let b = pick_bps(&[0, 1, 1_000, 9_999, 10_000, 10_001, 60_000], &mut rng);
            let l = pick_bps(&[0, 1, 5_000, 9_999, 10_000, 10_001, 60_000], &mut rng);
            let r = pick_bps(&[0, 1, 100, 9_999, 10_000, 10_001, 60_000], &mut rng);
            let f = pick_bps(&[0, 1, 50, 999, 1_000, 1_001, 60_000], &mut rng);
            let d = pick(&[0, 59, 60, 3_600, 604_800, 604_801, u64::MAX], &mut rng);
            let before = (q, p, x, b, l, r, f, d);

            let first = quote_terms(&full_bounds(), q, p, x, b, l, r, f, d);
            // Rejected calls preserve input state: retry is deterministic and
            // the baseline quote still succeeds afterwards.
            if first.is_err() {
                saw_reject = true;
                let retry = quote_terms(&full_bounds(), q, p, x, b, l, r, f, d);
                assert_eq!(
                    code_of(first),
                    code_of(retry),
                    "rejection not deterministic {ctx}"
                );
                assert_eq!((q, p, x, b, l, r, f, d), before, "inputs mutated {ctx}");
                assert!(spec_quote().is_ok(), "valid quote poisoned {ctx}");
                continue;
            }
            saw_ok = true;
            let t = first.unwrap();
            assert_eq!((q, p, x, b, l, r, f, d), before, "inputs mutated {ctx}");
            // Invariants hold on every accepted quote.
            assert_eq!(t.version, 1, "{ctx}");
            assert_eq!(t.collateral_amount, q, "{ctx}");
            assert_eq!(t.principal, p, "{ctx}");
            assert_eq!(t.term_rate_bps, r, "{ctx}");
            assert_eq!(t.fee_bps, f, "{ctx}");
            assert_eq!(t.duration_seconds, d, "{ctx}");
            assert_eq!(
                t.interest,
                whole_term_interest(p, r).unwrap(),
                "interest mismatch {ctx}"
            );
            assert_eq!(t.fee, protocol_fee(p, f).unwrap(), "fee mismatch {ctx}");
            assert_eq!(
                t.repayment_total,
                repayment_total(p, t.interest, t.fee).unwrap(),
                "repayment mismatch {ctx}"
            );
            assert_terms_match(&t, &t).unwrap();
            // A tampered copy never matches.
            let mut tampered = t;
            tampered.repayment_total = tampered.repayment_total.wrapping_add(1);
            assert!(assert_terms_match(&tampered, &t).is_err(), "{ctx}");
        }
    }
    if check_coverage {
        assert!(
            saw_ok && saw_reject,
            "sequence must cover accepts and rejects"
        );
    }
}

#[test]
fn req_50_generated_bounds_never_accept_out_of_range() {
    let seeds: Vec<u64> = match std::env::var("LENDING_FUZZ_SEED") {
        Ok(s) => vec![s.parse().expect("LENDING_FUZZ_SEED must be a u64")],
        Err(_) => (1..=64).collect(),
    };
    for seed in seeds {
        let mut rng = seed;
        for step in 0..64 {
            let ctx =
                format!("REQ-50 seed={seed} step={step}; replay with LENDING_FUZZ_SEED={seed}");
            // In-range baseline that must always succeed.
            let q = 1 + next_rng(&mut rng) % 1_000_000_000_000;
            let x = 1 + next_rng(&mut rng) % 1_000_000_000_000;
            let p = MIN_PRINCIPAL + next_rng(&mut rng) % (MAX_PRINCIPAL - MIN_PRINCIPAL + 1);
            let b = (next_rng(&mut rng) % 10_001) as u16;
            let l = (next_rng(&mut rng) % 10_001) as u16;
            let r = (next_rng(&mut rng) % 10_001) as u16;
            let f = (next_rng(&mut rng) % 1_001) as u16;
            let d = MIN_DURATION_SECONDS
                + next_rng(&mut rng) % (MAX_DURATION_SECONDS - MIN_DURATION_SECONDS + 1);
            // Cap principal at the eligible limit so bounds (not LTV) are tested.
            let raw = raw_value(q, x).unwrap();
            let buf = buffered_value(raw, b).unwrap();
            let lim = ltv_limit(buf, l).unwrap();
            let capped = p.min(lim).clamp(MIN_PRINCIPAL, MAX_PRINCIPAL);
            let lim2 = ltv_limit(buffered_value(raw_value(q, x).unwrap(), b).unwrap(), l).unwrap();
            if lim2 < MIN_PRINCIPAL {
                continue; // LTV admits nothing: covered by req_14, not bounds.
            }
            let p_ok = capped.min(lim2);
            let res = quote_terms(&full_bounds(), q, p_ok, x, b, l, r, f, d);
            assert!(res.is_ok(), "in-range quote rejected {ctx}");

            // Out-of-range mutations must fail with the bound's error.
            assert_eq!(
                code_of(quote_terms(&full_bounds(), 0, p_ok, x, b, l, r, f, d)),
                Some(CODE_INVALID_AMOUNT),
                "zero collateral accepted {ctx}"
            );
            assert_eq!(
                code_of(quote_terms(&full_bounds(), q, p_ok, x, b, l, r, f, 59)),
                Some(CODE_INVALID_DURATION),
                "short duration accepted {ctx}"
            );
            assert_eq!(
                code_of(quote_terms(&full_bounds(), q, p_ok, x, b, l, r, f, 604_801)),
                Some(CODE_INVALID_DURATION),
                "long duration accepted {ctx}"
            );
            assert_eq!(
                code_of(quote_terms(&full_bounds(), q, p_ok, x, b, l, 10_001, f, d)),
                Some(CODE_INVALID_RATE),
                "high rate accepted {ctx}"
            );
        }
    }
}

#[test]
fn req_51_generated_formulas_match_staged_integer_math() {
    let seeds: Vec<u64> = match std::env::var("LENDING_FUZZ_SEED") {
        Ok(s) => vec![s.parse().expect("LENDING_FUZZ_SEED must be a u64")],
        Err(_) => (1..=64).collect(),
    };
    for seed in seeds {
        let mut rng = seed;
        for step in 0..128 {
            let ctx =
                format!("REQ-51 seed={seed} step={step}; replay with LENDING_FUZZ_SEED={seed}");
            let q = next_rng(&mut rng) % 1_000_000_000_001;
            let x = next_rng(&mut rng) % 1_000_000_000_001;
            let b = (next_rng(&mut rng) % 10_001) as u16;
            let l = (next_rng(&mut rng) % 10_001) as u16;
            let p = next_rng(&mut rng) % 10_000_000_001;
            let r = (next_rng(&mut rng) % 10_001) as u16;
            let f = (next_rng(&mut rng) % 1_001) as u16;

            // Independent u128 reference mirrors the spec formulas exactly.
            let raw_ref = (q as u128) * (x as u128) / 1_000_000;
            if raw_ref > u64::MAX as u128 {
                assert_eq!(code_of(raw_value(q, x)), Some(CODE_ARITHMETIC), "{ctx}");
                continue;
            }
            assert_eq!(raw_value(q, x).unwrap(), raw_ref as u64, "{ctx}");

            let buf_ref = raw_ref * (10_000 - b as u128) / 10_000;
            assert_eq!(
                buffered_value(raw_ref as u64, b).unwrap(),
                buf_ref as u64,
                "{ctx}"
            );

            let ltv_ref = buf_ref * (l as u128) / 10_000;
            assert_eq!(
                ltv_limit(buf_ref as u64, l).unwrap(),
                ltv_ref as u64,
                "{ctx}"
            );
            assert_eq!(
                eligible_limit(ltv_ref as u64, MAX_PRINCIPAL),
                ltv_ref.min(MAX_PRINCIPAL as u128) as u64
            );

            let i_ref = (p as u128) * (r as u128) / 10_000;
            let f_ref = (p as u128) * (f as u128) / 10_000;
            if i_ref > u64::MAX as u128 {
                assert_eq!(
                    code_of(whole_term_interest(p, r)),
                    Some(CODE_ARITHMETIC),
                    "{ctx}"
                );
                continue;
            }
            if f_ref > u64::MAX as u128 {
                assert_eq!(code_of(protocol_fee(p, f)), Some(CODE_ARITHMETIC), "{ctx}");
                continue;
            }
            assert_eq!(whole_term_interest(p, r).unwrap(), i_ref as u64, "{ctx}");
            assert_eq!(protocol_fee(p, f).unwrap(), f_ref as u64, "{ctx}");

            let rep_ref = (p as u128) + i_ref + f_ref;
            if rep_ref > u64::MAX as u128 {
                assert_eq!(
                    code_of(repayment_total(p, i_ref as u64, f_ref as u64)),
                    Some(CODE_ARITHMETIC),
                    "{ctx}"
                );
                continue;
            }
            assert_eq!(
                repayment_total(p, i_ref as u64, f_ref as u64).unwrap(),
                rep_ref as u64,
                "{ctx}"
            );
        }
    }
}
