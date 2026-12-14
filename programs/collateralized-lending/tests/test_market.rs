//! Requirement tests for IX-01..03 market initialization/configuration.
mod common;

use anchor_lang::{prelude::Pubkey, AnchorSerialize};
use common::market::*;
use solana_keypair::Keypair;
use solana_signer::Signer;

fn assert_account_size_matches_schema<T: AnchorSerialize>(account: &[u8], expected: &T) {
    let mut serialized = Vec::new();
    expected
        .serialize(&mut serialized)
        .expect("serialize expected schema");
    assert_eq!(
        account.len(),
        8 + serialized.len(),
        "discriminator + fixed Borsh schema"
    );
}

#[test]
fn req_22_unauthorized_first_market_bootstrap_is_rejected() {
    let mut fx = boot();
    let ids = fx.ids();
    let attacker = Keypair::new();
    // The attacker can pay rent so execution reaches the authorization gate
    // instead of failing on account funding.
    fund(&mut fx.svm, &attacker);
    let before = [
        account_data(&fx.svm, fx.collateral_mint),
        account_data(&fx.svm, fx.usdc_mint),
        account_data(&fx.svm, fx.collateral_reserve),
        account_data(&fx.svm, fx.usdc_reserve),
    ];
    let result = send(
        &mut fx.svm,
        &fx.bootstrap,
        &[&fx.bootstrap, &attacker],
        init_market_ix(ids, attacker.pubkey(), InitLimits::default()),
    );
    assert!(
        result
            .as_ref()
            .is_err_and(|error| error.contains("Unauthorized")),
        "expected bootstrap authorization error, got {result:?}"
    );
    assert!(fx.svm.get_account(&fx.market).is_none());
    assert!(fx.svm.get_account(&fx.oracle).is_none());
    assert_eq!(
        before,
        [
            account_data(&fx.svm, fx.collateral_mint),
            account_data(&fx.svm, fx.usdc_mint),
            account_data(&fx.svm, fx.collateral_reserve),
            account_data(&fx.svm, fx.usdc_reserve),
        ],
        "failed init must not modify token accounts"
    );
}

#[test]
fn req_22_bootstrap_initializes_market_and_oracle_once() {
    let mut fx = boot();
    let ids = fx.ids();
    let bootstrap = fx.bootstrap.insecure_clone();
    let result = send(
        &mut fx.svm,
        &bootstrap,
        &[&bootstrap],
        init_market_ix(ids, bootstrap.pubkey(), InitLimits::default()),
    );
    assert!(result.is_ok(), "authorized bootstrap failed: {result:?}");

    let (expected_market, market_bump) =
        Pubkey::find_program_address(&[MARKET_SEED, &MARKET_ID.to_le_bytes()], &LENDING_ID);
    let (expected_oracle, oracle_bump) =
        Pubkey::find_program_address(&[ORACLE_SEED, expected_market.as_ref()], &LENDING_ID);
    assert_eq!(fx.market, expected_market);
    assert_eq!(fx.oracle, expected_oracle);
    let market = read_market(&fx.svm, fx.market).expect("initialized Market");
    let oracle = read_oracle(&fx.svm, fx.oracle).expect("initialized TestOracle");
    let profile = bootstrap.pubkey();
    assert_eq!(market.schema_version, 1);
    assert_eq!(market.market_id, MARKET_ID);
    assert_eq!(market.admin, profile);
    assert_eq!(market.oracle_publisher, profile);
    assert_eq!(market.mock_issuer, profile);
    assert_eq!(market.treasury_wallet, profile);
    assert_eq!(market.collateral_mint, fx.collateral_mint);
    assert_eq!(market.usdc_mint, fx.usdc_mint);
    assert_eq!(market.collateral_token_program, TOKEN_2022_PROGRAM);
    assert_eq!(market.usdc_token_program, CLASSIC_TOKEN_PROGRAM);
    assert_eq!(market.oracle, fx.oracle);
    assert_eq!(market.swap_program, test_swap::ID);
    assert_eq!(market.venue, fx.venue);
    assert_eq!(market.rent_payer, profile);
    assert_eq!(market.collateral_decimals, DECIMALS);
    assert_eq!(market.usdc_decimals, DECIMALS);
    assert_eq!(market.request_seq, 0);
    assert_eq!(market.limits.min_duration_seconds, MIN_DURATION);
    assert_eq!(market.limits.max_duration_seconds, MAX_DURATION);
    assert_eq!(market.limits.min_principal, MIN_PRINCIPAL);
    assert_eq!(market.limits.max_principal, MAX_PRINCIPAL);
    assert_eq!(market.limits.max_collateral, MAX_COLLATERAL);
    assert_eq!(market.limits.max_term_rate_bps, MAX_TERM_RATE_BPS);
    assert_eq!(market.limits.max_fee_bps, MAX_FEE_BPS);
    assert_eq!(market.fee_bps, INITIAL_FEE_BPS);
    assert_eq!(market.max_ltv_bps, INITIAL_LTV_BPS);
    assert_eq!(market.volatility_buffer_bps, INITIAL_BUFFER_BPS);
    assert!(!market.paused);
    assert_eq!(market.oracle_max_age_seconds, MAX_ORACLE_AGE);
    assert_eq!(market.max_confidence_bps, MAX_CONFIDENCE_BPS);
    assert_eq!(market.max_price_units, MAX_PRICE_UNITS);
    assert_eq!(market.min_proceeds_bps, LIQUIDATION_RATIO_BPS);
    assert_eq!(market.funding_window_seconds, FUNDING_WINDOW);
    assert_eq!(market.drawdown_window_seconds, DRAWDOWN_WINDOW);
    assert_eq!(market.bump, market_bump);
    let market_account = fx.svm.get_account(&fx.market).expect("Market account");
    assert_eq!(
        market_account.data.len(),
        MARKET_ACCOUNT_BYTES,
        "spec allocation summary: Market is 499 bytes"
    );
    assert_account_size_matches_schema(&market_account.data, &market);

    let clock = read_clock(&fx.svm);
    assert_eq!(oracle.schema_version, 1);
    assert_eq!(oracle.market, fx.market);
    assert_eq!(oracle.publisher, profile);
    assert_eq!(oracle.rent_payer, profile);
    assert_eq!(oracle.price_units, INITIAL_PRICE);
    assert_eq!(oracle.confidence_units, 0);
    assert_eq!(oracle.published_at, clock.unix_timestamp);
    assert!(oracle.has_observation);
    assert_eq!(oracle.bump, oracle_bump);
    let oracle_account = fx.svm.get_account(&fx.oracle).expect("oracle account");
    assert_eq!(
        oracle_account.data.len(),
        ORACLE_ACCOUNT_BYTES,
        "spec allocation summary: TestOracle is 131 bytes"
    );
    assert_account_size_matches_schema(&oracle_account.data, &oracle);

    let market_before = account_data(&fx.svm, fx.market);
    let oracle_before = account_data(&fx.svm, fx.oracle);
    let second = send(
        &mut fx.svm,
        &bootstrap,
        &[&bootstrap],
        init_market_ix(ids, bootstrap.pubkey(), InitLimits::default()),
    );
    assert!(second.is_err(), "market must not initialize twice");
    assert_eq!(account_data(&fx.svm, fx.market), market_before);
    assert_eq!(account_data(&fx.svm, fx.oracle), oracle_before);
}

#[test]
fn req_28_market_initialization_rejects_out_of_profile_limits_atomically() {
    let mut fx = boot();
    let ids = fx.ids();
    let bootstrap = fx.bootstrap.insecure_clone();
    let invalid = InitLimits {
        max_duration_seconds: MAX_DURATION + 1,
        ..InitLimits::default()
    };
    let result = send(
        &mut fx.svm,
        &bootstrap,
        &[&bootstrap],
        init_market_ix(ids, bootstrap.pubkey(), invalid),
    );
    assert!(
        result
            .as_ref()
            .is_err_and(|error| error.contains("InvalidConfiguration")),
        "out-of-profile limits accepted: {result:?}"
    );
    assert!(fx.svm.get_account(&fx.market).is_none());
    assert!(fx.svm.get_account(&fx.oracle).is_none());
}

#[test]
fn req_44_req_46_market_bootstrap_rejects_substituted_accounts_and_profiles() {
    let cases: [(&str, usize); 5] = [
        ("market PDA", 1),
        ("oracle PDA", 2),
        ("token program", 5),
        ("issuer identity", 7),
        ("test-swap program", 10),
    ];
    for (label, account_index) in cases {
        let mut fx = boot();
        let ids = fx.ids();
        let bootstrap = fx.bootstrap.insecure_clone();
        let mut ix = init_market_ix(ids, bootstrap.pubkey(), InitLimits::default());
        ix.accounts[account_index].pubkey = Pubkey::new_unique();
        let result = send(&mut fx.svm, &bootstrap, &[&bootstrap], ix);
        assert!(result.is_err(), "substituted {label} accepted");
        assert!(fx.svm.get_account(&fx.market).is_none());
        assert!(fx.svm.get_account(&fx.oracle).is_none());
    }

    let mut fx = boot();
    let ids = fx.ids();
    let bootstrap = fx.bootstrap.insecure_clone();
    let mut ix = init_market_ix(ids, bootstrap.pubkey(), InitLimits::default());
    ix.accounts[3].pubkey = fx.usdc_mint;
    let result = send(&mut fx.svm, &bootstrap, &[&bootstrap], ix);
    assert!(result.is_err(), "wrong mint/program pairing accepted");
    assert!(fx.svm.get_account(&fx.market).is_none());
    assert!(fx.svm.get_account(&fx.oracle).is_none());
}

#[test]
fn req_23_req_49_req_61_admin_can_change_only_fee_ltv_buffer_and_pause() {
    let mut fx = boot();
    let ids = fx.ids();
    let admin = fx.bootstrap.insecure_clone();
    let init = send(
        &mut fx.svm,
        &admin,
        &[&admin],
        init_market_ix(ids, admin.pubkey(), InitLimits::default()),
    );
    assert!(init.is_ok(), "market setup failed: {init:?}");
    let before = read_market(&fx.svm, fx.market).unwrap();
    let result = send(
        &mut fx.svm,
        &admin,
        &[&admin],
        set_market_params_ix(fx.market, admin.pubkey(), 75, 4_000, 2_500, true),
    );
    assert!(result.is_ok(), "admin update failed: {result:?}");
    let after = read_market(&fx.svm, fx.market).unwrap();
    let mut expected = before.clone();
    expected.fee_bps = 75;
    expected.max_ltv_bps = 4_000;
    expected.volatility_buffer_bps = 2_500;
    expected.paused = true;
    assert_eq!(
        after, expected,
        "only the four mutable configuration fields change"
    );
    assert_eq!(
        after.treasury_wallet,
        admin.pubkey(),
        "treasury is pinned at bootstrap"
    );

    let before_pause = account_data(&fx.svm, fx.market);
    let pause_again = send(
        &mut fx.svm,
        &admin,
        &[&admin],
        set_paused_ix(fx.market, admin.pubkey(), true),
    );
    assert!(pause_again.is_ok(), "pause setter must be idempotent");
    assert_eq!(account_data(&fx.svm, fx.market), before_pause);

    for (fee, ltv, buffer) in [
        (MAX_FEE_BPS + 1, 5_000, 1_000),
        (75, 10_001, 1_000),
        (75, 5_000, 10_001),
    ] {
        let before_invalid = account_data(&fx.svm, fx.market);
        let invalid = send(
            &mut fx.svm,
            &admin,
            &[&admin],
            set_market_params_ix(fx.market, admin.pubkey(), fee, ltv, buffer, false),
        );
        assert!(
            invalid.is_err(),
            "invalid config accepted: {fee}/{ltv}/{buffer}"
        );
        assert_eq!(account_data(&fx.svm, fx.market), before_invalid);
    }

    let attacker = Keypair::new();
    fund(&mut fx.svm, &attacker);
    let before_unauthorized = account_data(&fx.svm, fx.market);
    let unauthorized = send(
        &mut fx.svm,
        &admin,
        &[&admin, &attacker],
        set_market_params_ix(fx.market, attacker.pubkey(), 80, 5_000, 1_000, false),
    );
    assert!(
        unauthorized
            .as_ref()
            .is_err_and(|error| error.contains("Unauthorized")),
        "non-admin update did not return Unauthorized: {unauthorized:?}"
    );
    assert_eq!(account_data(&fx.svm, fx.market), before_unauthorized);
}
