//! Requirement-named behavioral tests for the executable test-swap venue.
//! VX-01/02/03 operate on real token accounts through real token CPIs.
//! Fuzz/sequence coverage lives in test_venue_fuzz.rs.
mod common;

use common::venue::*;
use solana_instruction::error::InstructionError;
use solana_signer::Signer;
use solana_transaction_error::TransactionError;

// Anchor custom error codes for test-swap, in error.rs declaration order.
const CODE_UNAUTHORIZED: u32 = 6000;
const CODE_INVALID_MINT: u32 = 6002;
const CODE_INVALID_AMOUNT: u32 = 6005;
const CODE_ARITHMETIC: u32 = 6006;
const CODE_INSUFFICIENT_RESERVES: u32 = 6007;
const CODE_OUTPUT_BELOW_MINIMUM: u32 = 6008;

fn err_code(r: &litesvm::types::TransactionResult) -> Option<u32> {
    match r {
        Ok(_) => None,
        Err(e) => match &e.err {
            TransactionError::InstructionError(_, InstructionError::Custom(c)) => Some(*c),
            _ => None,
        },
    }
}

#[test]
fn req_62_initializes_venue_with_separate_reserves_and_initial_price() {
    let fx = boot();
    let Fixture {
        mut svm,
        payer: payer_key,
        operator: operator_key,
        user: user_key,
        spcx_mint: spcx,
        usdc_mint: usdc,
    } = fx;
    let (operator, payer, __user) = (operator_key.pubkey(), payer_key.pubkey(), user_key.pubkey());

    let (venue, vb, authority, ab, collateral_reserve, cb, usdc_reserve, ub) = venue_pdas(7);

    send(
        &mut svm,
        &[&payer_key, &operator_key],
        init_venue_ix(
            &operator,
            &payer,
            &venue,
            &authority,
            &collateral_reserve,
            &usdc_reserve,
            &spcx,
            &usdc,
            7,
        ),
    )
    .expect("init_venue succeeds");

    let v = read_venue(&svm, &venue);
    assert_eq!(v.schema_version, 1);
    assert_eq!(v.venue_id, 7);
    assert_eq!(v.operator, operator);
    assert_eq!(v.collateral_mint, spcx);
    assert_eq!(v.usdc_mint, usdc);
    assert_eq!(v.collateral_token_program, TOKEN_2022);
    assert_eq!(v.usdc_token_program, CLASSIC_TOKEN);
    assert_eq!(v.authority, authority);
    assert_eq!(v.collateral_reserve, collateral_reserve);
    assert_eq!(v.usdc_reserve, usdc_reserve);
    assert_eq!(v.rent_payer, payer);
    assert_eq!(v.price_units, INITIAL_PRICE);
    assert_eq!(v.bump, vb);
    assert_eq!(v.authority_bump, ab);
    assert_eq!(v.collateral_reserve_bump, cb);
    assert_eq!(v.usdc_reserve_bump, ub);

    // Reserves are separate real token accounts under the right programs.
    assert_eq!(token_balance(&svm, &collateral_reserve), 0);
    assert_eq!(token_balance(&svm, &usdc_reserve), 0);
    let spcx_acc = svm.get_account(&collateral_reserve).unwrap();
    let usdc_acc = svm.get_account(&usdc_reserve).unwrap();
    assert_eq!(spcx_acc.owner, TOKEN_2022);
    assert_eq!(usdc_acc.owner, CLASSIC_TOKEN);

    // Second initialization of the same venue fails; original is unchanged.
    let before = read_venue(&svm, &venue);
    let retry = send(
        &mut svm,
        &[&payer_key, &operator_key],
        init_venue_ix(
            &operator,
            &payer,
            &venue,
            &authority,
            &collateral_reserve,
            &usdc_reserve,
            &spcx,
            &usdc,
            7,
        ),
    );
    assert!(retry.is_err(), "re-init must fail");
    assert_eq!(read_venue(&svm, &venue).price_units, before.price_units);
}

#[test]
fn req_28_rejects_invalid_venue_profile_and_bounds_atomically() {
    // Wrong mint decimals (9 instead of 6).
    {
        let fx = boot();
        let Fixture {
            mut svm,
            payer: payer_key,
            operator: operator_key,
            user: user_key,
            spcx_mint: _spcx,
            usdc_mint: usdc,
        } = fx;
        let (operator, payer, _user) =
            (operator_key.pubkey(), payer_key.pubkey(), user_key.pubkey());

        let bad_mint = create_mint(&mut svm, &payer_key, TOKEN_2022, 9, &operator, None);
        let (venue, _, authority, _, cr, _, ur, _) = venue_pdas(1);
        let r = send(
            &mut svm,
            &[&payer_key, &operator_key],
            init_venue_ix(
                &operator, &payer, &venue, &authority, &cr, &ur, &bad_mint, &usdc, 1,
            ),
        );
        assert_eq!(err_code(&r), Some(CODE_INVALID_MINT));
        assert!(svm.get_account(&venue).is_none());
    }
    // Freeze authority set on collateral mint.
    {
        let fx = boot();
        let Fixture {
            mut svm,
            payer: payer_key,
            operator: operator_key,
            user: user_key,
            spcx_mint: _spcx,
            usdc_mint: usdc,
        } = fx;
        let (operator, payer, _user) =
            (operator_key.pubkey(), payer_key.pubkey(), user_key.pubkey());

        let bad_mint = create_mint(
            &mut svm,
            &payer_key,
            TOKEN_2022,
            6,
            &operator,
            Some(&operator),
        );
        let (venue, _, authority, _, cr, _, ur, _) = venue_pdas(1);
        let r = send(
            &mut svm,
            &[&payer_key, &operator_key],
            init_venue_ix(
                &operator, &payer, &venue, &authority, &cr, &ur, &bad_mint, &usdc, 1,
            ),
        );
        assert_eq!(err_code(&r), Some(CODE_INVALID_MINT));
        assert!(svm.get_account(&venue).is_none());
    }
    // Mint authority is not the operator.
    {
        let fx = boot();
        let Fixture {
            mut svm,
            payer: payer_key,
            operator: operator_key,
            user: user_key,
            spcx_mint: _spcx,
            usdc_mint: usdc,
        } = fx;
        let (operator, payer, _user) =
            (operator_key.pubkey(), payer_key.pubkey(), user_key.pubkey());

        let stranger = solana_keypair::Keypair::new();
        let bad_mint = create_mint(
            &mut svm,
            &payer_key,
            TOKEN_2022,
            6,
            &stranger.pubkey(),
            None,
        );
        let (venue, _, authority, _, cr, _, ur, _) = venue_pdas(1);
        let r = send(
            &mut svm,
            &[&payer_key, &operator_key],
            init_venue_ix(
                &operator, &payer, &venue, &authority, &cr, &ur, &bad_mint, &usdc, 1,
            ),
        );
        assert_eq!(err_code(&r), Some(CODE_INVALID_MINT));
        assert!(svm.get_account(&venue).is_none());
    }
    // Swapped programs: classic mint presented as collateral.
    {
        let fx = boot();
        let Fixture {
            mut svm,
            payer: payer_key,
            operator: operator_key,
            user: user_key,
            spcx_mint: _spcx,
            usdc_mint: usdc,
        } = fx;
        let (operator, payer, _user) =
            (operator_key.pubkey(), payer_key.pubkey(), user_key.pubkey());

        let (venue, _, authority, _, cr, _, ur, _) = venue_pdas(1);
        let r = send(
            &mut svm,
            &[&payer_key, &operator_key],
            init_venue_ix(
                &operator, &payer, &venue, &authority, &cr, &ur, &usdc, &usdc, 1,
            ),
        );
        assert!(r.is_err(), "swapped mints must fail");
        assert!(svm.get_account(&venue).is_none());
    }
    // Wrong reserve PDAs.
    {
        let fx = boot();
        let Fixture {
            mut svm,
            payer: payer_key,
            operator: operator_key,
            user: user_key,
            spcx_mint: spcx,
            usdc_mint: usdc,
        } = fx;
        let (operator, payer, _user) =
            (operator_key.pubkey(), payer_key.pubkey(), user_key.pubkey());

        let (venue, _, authority, _, _, _, _, _) = venue_pdas(1);
        let (other, ..) = venue_pdas(999);
        let (_, _, _, _, wrong_cr, _, wrong_ur, _) = venue_pdas(999);
        let _ = other;
        let r = send(
            &mut svm,
            &[&payer_key, &operator_key],
            init_venue_ix(
                &operator, &payer, &venue, &authority, &wrong_cr, &wrong_ur, &spcx, &usdc, 1,
            ),
        );
        assert!(r.is_err(), "wrong reserve PDAs must fail");
        assert!(svm.get_account(&venue).is_none());
    }
}

#[test]
fn req_46_rejects_noncanonical_token_program_or_mint() {
    // Classic-program mint presented as the Token-2022 collateral mint.
    {
        let fx = boot();
        let Fixture {
            mut svm,
            payer: payer_key,
            operator: operator_key,
            user: user_key,
            spcx_mint: _spcx,
            usdc_mint: usdc,
        } = fx;
        let (operator, payer, _user) =
            (operator_key.pubkey(), payer_key.pubkey(), user_key.pubkey());

        let classic_mint_as_collateral =
            create_mint(&mut svm, &payer_key, CLASSIC_TOKEN, 6, &operator, None);
        let (venue, _, authority, _, cr, _, ur, _) = venue_pdas(1);
        let r = send(
            &mut svm,
            &[&payer_key, &operator_key],
            init_venue_ix(
                &operator,
                &payer,
                &venue,
                &authority,
                &cr,
                &ur,
                &classic_mint_as_collateral,
                &usdc,
                1,
            ),
        );
        // Wrong-program mints fail while Anchor creates the reserves, before
        // the handler runs: the token program rejects its own CPI. The
        // requirement is atomic rejection with nothing created, so no exact
        // venue error code is pinned here (decimals/authority cases in
        // req_28 reach the handler and assert CODE_INVALID_MINT exactly).
        assert!(r.is_err(), "swapped mints must fail: {r:?}");
        assert!(svm.get_account(&venue).is_none());
    }
    // Classic mint account owned by Token-2022 presented as USDC.
    {
        let fx = boot();
        let Fixture {
            mut svm,
            payer: payer_key,
            operator: operator_key,
            user: user_key,
            spcx_mint: spcx,
            usdc_mint: _usdc,
        } = fx;
        let (operator, payer, _user) =
            (operator_key.pubkey(), payer_key.pubkey(), user_key.pubkey());

        let t22_mint_as_usdc = create_mint(&mut svm, &payer_key, TOKEN_2022, 6, &operator, None);
        let (venue, _, authority, _, cr, _, ur, _) = venue_pdas(1);
        let r = send(
            &mut svm,
            &[&payer_key, &operator_key],
            init_venue_ix(
                &operator,
                &payer,
                &venue,
                &authority,
                &cr,
                &ur,
                &spcx,
                &t22_mint_as_usdc,
                1,
            ),
        );
        // Same CPI-layer rejection for the USDC side: atomic, no venue.
        assert!(r.is_err(), "swapped mints must fail: {r:?}");
        assert!(svm.get_account(&venue).is_none());
    }
}

#[test]
fn req_62_only_operator_sets_price() {
    let fx = boot();
    let Fixture {
        mut svm,
        payer: payer_key,
        operator: operator_key,
        user: user_key,
        spcx_mint: spcx,
        usdc_mint: usdc,
    } = fx;
    let (operator, __payer, user) = (operator_key.pubkey(), payer_key.pubkey(), user_key.pubkey());

    let (venue, _, _, _) =
        init_funded_venue(&mut svm, &payer_key, &operator_key, spcx, usdc, 3, 0, 0);

    // Non-operator cannot set the price.
    let r = send(
        &mut svm,
        &[&payer_key, &user_key],
        set_price_ix(&user, &venue, 1_000),
    );
    assert_eq!(err_code(&r), Some(CODE_UNAUTHORIZED));
    assert_eq!(read_venue(&svm, &venue).price_units, INITIAL_PRICE);

    // Out-of-range price is rejected; stored price unchanged.
    let r = send(
        &mut svm,
        &[&payer_key, &operator_key],
        set_price_ix(&operator, &venue, 1_000_000_000_001),
    );
    assert_eq!(err_code(&r), Some(CODE_INVALID_AMOUNT));
    assert_eq!(read_venue(&svm, &venue).price_units, INITIAL_PRICE);

    // Operator sets a valid price, including zero and the maximum.
    for price in [0, 1, INITIAL_PRICE, 1_000_000_000_000] {
        send(
            &mut svm,
            &[&payer_key, &operator_key],
            set_price_ix(&operator, &venue, price),
        )
        .unwrap_or_else(|e| panic!("set_price({price}): {e:?}"));
        let v = read_venue(&svm, &venue);
        assert_eq!(v.price_units, price);
        // Only the price changes.
        assert_eq!(v.operator, operator);
        assert_eq!(v.collateral_mint, spcx);
    }
}

#[test]
fn req_51_calculates_venue_output_with_checked_flooring() {
    let fx = boot();
    let Fixture {
        mut svm,
        payer: payer_key,
        operator: operator_key,
        user: user_key,
        spcx_mint: spcx,
        usdc_mint: usdc,
    } = fx;
    let (operator, __payer, user) = (operator_key.pubkey(), payer_key.pubkey(), user_key.pubkey());

    let (venue, authority, cr, ur) = init_funded_venue(
        &mut svm,
        &payer_key,
        &operator_key,
        spcx,
        usdc,
        5,
        1_000_000_000_000,
        1_000_000_000_000,
    );

    // Exact: 100 SPCX at 125 USDC -> 12,500 USDC.
    let src = create_token_account(&mut svm, &payer_key, &spcx, &user, TOKEN_2022);
    let dst = create_token_account(&mut svm, &payer_key, &usdc, &user, CLASSIC_TOKEN);
    mint_to(
        &mut svm,
        &payer_key,
        &spcx,
        &src,
        &operator_key,
        100_000_000,
        TOKEN_2022,
    );
    send(
        &mut svm,
        &[&payer_key, &user_key],
        swap_ix(
            &user,
            &venue,
            &authority,
            &src,
            &dst,
            &cr,
            &ur,
            &spcx,
            &usdc,
            100_000_000,
            12_500_000_000,
        ),
    )
    .expect("exact swap");
    assert_eq!(token_balance(&svm, &dst), 12_500_000_000);

    // Flooring: price 1, 999_999 units -> 0 output; minimum 0 passes.
    send(
        &mut svm,
        &[&payer_key, &operator_key],
        set_price_ix(&operator, &venue, 1),
    )
    .expect("set price 1");
    let src2 = create_token_account(&mut svm, &payer_key, &spcx, &user, TOKEN_2022);
    let dst2 = create_token_account(&mut svm, &payer_key, &usdc, &user, CLASSIC_TOKEN);
    mint_to(
        &mut svm,
        &payer_key,
        &spcx,
        &src2,
        &operator_key,
        999_999,
        TOKEN_2022,
    );
    send(
        &mut svm,
        &[&payer_key, &user_key],
        swap_ix(
            &user, &venue, &authority, &src2, &dst2, &cr, &ur, &spcx, &usdc, 999_999, 0,
        ),
    )
    .expect("flooring swap");
    assert_eq!(token_balance(&svm, &dst2), 0);
    assert_eq!(token_balance(&svm, &src2), 0);

    // Overflow boundary: u64::MAX units at max price exceeds u64 output.
    let src3 = create_token_account(&mut svm, &payer_key, &spcx, &user, TOKEN_2022);
    let dst3 = create_token_account(&mut svm, &payer_key, &usdc, &user, CLASSIC_TOKEN);
    // Units exceed any fundable balance, but the checked output computation
    // runs before any transfer, so the arithmetic failure still precedes
    // balance movement; the source keeps its small funding.
    mint_to(
        &mut svm,
        &payer_key,
        &spcx,
        &src3,
        &operator_key,
        1_000_000,
        TOKEN_2022,
    );
    send(
        &mut svm,
        &[&payer_key, &operator_key],
        set_price_ix(&operator, &venue, 1_000_000_000_000),
    )
    .expect("set max price");
    let r = send(
        &mut svm,
        &[&payer_key, &user_key],
        swap_ix(
            &user,
            &venue,
            &authority,
            &src3,
            &dst3,
            &cr,
            &ur,
            &spcx,
            &usdc,
            u64::MAX,
            0,
        ),
    );
    assert_eq!(err_code(&r), Some(CODE_ARITHMETIC));
    assert_eq!(token_balance(&svm, &src3), 1_000_000);
}

#[test]
fn req_62_swap_uses_real_token_cpis() {
    let fx = boot();
    let Fixture {
        mut svm,
        payer: payer_key,
        operator: operator_key,
        user: user_key,
        spcx_mint: spcx,
        usdc_mint: usdc,
    } = fx;
    let (__operator, __payer, user) =
        (operator_key.pubkey(), payer_key.pubkey(), user_key.pubkey());

    let (venue, authority, cr, ur) = init_funded_venue(
        &mut svm,
        &payer_key,
        &operator_key,
        spcx,
        usdc,
        9,
        50_000_000,
        25_000_000_000,
    );
    let src = create_token_account(&mut svm, &payer_key, &spcx, &user, TOKEN_2022);
    let dst = create_token_account(&mut svm, &payer_key, &usdc, &user, CLASSIC_TOKEN);
    mint_to(
        &mut svm,
        &payer_key,
        &spcx,
        &src,
        &operator_key,
        10_000_000,
        TOKEN_2022,
    );

    // 8 SPCX at 125 USDC -> 1,000 USDC.
    send(
        &mut svm,
        &[&payer_key, &user_key],
        swap_ix(
            &user,
            &venue,
            &authority,
            &src,
            &dst,
            &cr,
            &ur,
            &spcx,
            &usdc,
            8_000_000,
            1_000_000_000,
        ),
    )
    .expect("swap");

    // Exact balance deltas across all four real token accounts.
    assert_eq!(token_balance(&svm, &src), 2_000_000);
    assert_eq!(token_balance(&svm, &dst), 1_000_000_000);
    assert_eq!(token_balance(&svm, &cr), 50_000_000 + 8_000_000);
    assert_eq!(token_balance(&svm, &ur), 25_000_000_000 - 1_000_000_000);
}

#[test]
fn req_29_swap_failures_preserve_all_token_balances() {
    let fx = boot();
    let Fixture {
        mut svm,
        payer: payer_key,
        operator: operator_key,
        user: user_key,
        spcx_mint: spcx,
        usdc_mint: usdc,
    } = fx;
    let (__operator, __payer, user) =
        (operator_key.pubkey(), payer_key.pubkey(), user_key.pubkey());

    let (venue, authority, cr, ur) = init_funded_venue(
        &mut svm,
        &payer_key,
        &operator_key,
        spcx,
        usdc,
        11,
        50_000_000,
        1_000_000_000,
    );
    let src = create_token_account(&mut svm, &payer_key, &spcx, &user, TOKEN_2022);
    let dst = create_token_account(&mut svm, &payer_key, &usdc, &user, CLASSIC_TOKEN);
    mint_to(
        &mut svm,
        &payer_key,
        &spcx,
        &src,
        &operator_key,
        10_000_000,
        TOKEN_2022,
    );

    macro_rules! snap {
        () => {{
            (
                token_balance(&svm, &src),
                token_balance(&svm, &dst),
                token_balance(&svm, &cr),
                token_balance(&svm, &ur),
                read_venue(&svm, &venue).price_units,
            )
        }};
    }
    // 8 SPCX at 125 USDC -> 1,000 USDC output.
    let before = snap!();

    // Below-minimum output.
    let r = send(
        &mut svm,
        &[&payer_key, &user_key],
        swap_ix(
            &user,
            &venue,
            &authority,
            &src,
            &dst,
            &cr,
            &ur,
            &spcx,
            &usdc,
            8_000_000,
            1_000_000_001,
        ),
    );
    assert_eq!(err_code(&r), Some(CODE_OUTPUT_BELOW_MINIMUM));
    assert_eq!(snap!(), before);

    // Insufficient reserve inventory (asks 50 SPCX -> 6,250 USDC > 1,000 reserve).
    let r = send(
        &mut svm,
        &[&payer_key, &user_key],
        swap_ix(
            &user, &venue, &authority, &src, &dst, &cr, &ur, &spcx, &usdc, 50_000_000, 0,
        ),
    );
    assert_eq!(err_code(&r), Some(CODE_INSUFFICIENT_RESERVES));
    assert_eq!(snap!(), before);

    // Swapped reserve accounts.
    let r = send(
        &mut svm,
        &[&payer_key, &user_key],
        swap_ix(
            &user, &venue, &authority, &src, &dst, &ur, &cr, &spcx, &usdc, 1_000_000, 0,
        ),
    );
    assert!(r.is_err(), "swapped reserves must fail");
    assert_eq!(snap!(), before);

    // Unfunded source: token-program CPI failure, nothing moves.
    let empty = create_token_account(&mut svm, &payer_key, &spcx, &user, TOKEN_2022);
    let r = send(
        &mut svm,
        &[&payer_key, &user_key],
        swap_ix(
            &user, &venue, &authority, &empty, &dst, &cr, &ur, &spcx, &usdc, 1_000_000, 0,
        ),
    );
    assert!(r.is_err(), "empty source must fail");
    assert_eq!(snap!(), before);

    // Zero-amount swap is rejected.
    let r = send(
        &mut svm,
        &[&payer_key, &user_key],
        swap_ix(
            &user, &venue, &authority, &src, &dst, &cr, &ur, &spcx, &usdc, 0, 0,
        ),
    );
    assert_eq!(err_code(&r), Some(CODE_INVALID_AMOUNT));
    assert_eq!(snap!(), before);
}

#[test]
fn req_62_operator_top_up_restores_liquidity() {
    let fx = boot();
    let Fixture {
        mut svm,
        payer: payer_key,
        operator: operator_key,
        user: user_key,
        spcx_mint: spcx,
        usdc_mint: usdc,
    } = fx;
    let (operator, __payer, user) = (operator_key.pubkey(), payer_key.pubkey(), user_key.pubkey());

    let (venue, authority, cr, ur) = init_funded_venue(
        &mut svm,
        &payer_key,
        &operator_key,
        spcx,
        usdc,
        13,
        100_000_000,
        1_000_000_000,
    );
    let src = create_token_account(&mut svm, &payer_key, &spcx, &user, TOKEN_2022);
    let dst = create_token_account(&mut svm, &payer_key, &usdc, &user, CLASSIC_TOKEN);
    mint_to(
        &mut svm,
        &payer_key,
        &spcx,
        &src,
        &operator_key,
        20_000_000,
        TOKEN_2022,
    );

    // Drain the USDC reserve exactly: 8 SPCX -> 1,000 USDC.
    send(
        &mut svm,
        &[&payer_key, &user_key],
        swap_ix(
            &user,
            &venue,
            &authority,
            &src,
            &dst,
            &cr,
            &ur,
            &spcx,
            &usdc,
            8_000_000,
            1_000_000_000,
        ),
    )
    .expect("drain");
    assert_eq!(token_balance(&svm, &ur), 0);

    // Next swap fails on empty reserves.
    let r = send(
        &mut svm,
        &[&payer_key, &user_key],
        swap_ix(
            &user, &venue, &authority, &src, &dst, &cr, &ur, &spcx, &usdc, 1, 0,
        ),
    );
    assert_eq!(err_code(&r), Some(CODE_INSUFFICIENT_RESERVES));

    // Operator tops up with an ordinary token transfer; swaps resume.
    let op_src = create_token_account(&mut svm, &payer_key, &usdc, &operator, CLASSIC_TOKEN);
    mint_to(
        &mut svm,
        &payer_key,
        &usdc,
        &op_src,
        &operator_key,
        1_000_000,
        CLASSIC_TOKEN,
    );
    token_transfer(
        &mut svm,
        &payer_key,
        &usdc,
        &op_src,
        &ur,
        &operator_key,
        1_000_000,
        CLASSIC_TOKEN,
    );
    send(
        &mut svm,
        &[&payer_key, &user_key],
        swap_ix(
            &user, &venue, &authority, &src, &dst, &cr, &ur, &spcx, &usdc, 1, 0,
        ),
    )
    .expect("swap after top-up");
    assert_eq!(token_balance(&svm, &dst), 1_000_000_000 + 125);
}
