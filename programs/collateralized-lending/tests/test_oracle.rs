//! Requirement tests for IX-06's publisher-only, chain-timestamped TestOracle.
mod common;

use anchor_lang::prelude::Pubkey;
use common::market::*;
use solana_keypair::Keypair;
use solana_signer::Signer;

#[test]
fn req_53_publisher_updates_oracle_with_chain_time_only() {
    let mut fx = boot();
    let ids = fx.ids();
    let publisher = fx.bootstrap.insecure_clone();
    let init = send(
        &mut fx.svm,
        &publisher,
        &[&publisher],
        init_market_ix(ids, publisher.pubkey(), InitLimits::default()),
    );
    assert!(init.is_ok(), "market setup failed: {init:?}");

    let mut clock = read_clock(&fx.svm);
    clock.unix_timestamp = 1_700_000_000;
    set_clock(&mut fx.svm, &clock);
    let update = send(
        &mut fx.svm,
        &publisher,
        &[&publisher],
        refresh_oracle_ix(
            fx.market,
            fx.oracle,
            publisher.pubkey(),
            250_000_000,
            2_500_000,
        ),
    );
    assert!(update.is_ok(), "publisher update failed: {update:?}");
    let oracle = read_oracle(&fx.svm, fx.oracle).unwrap();
    assert_eq!(oracle.market, fx.market);
    assert_eq!(oracle.price_units, 250_000_000);
    assert_eq!(oracle.confidence_units, 2_500_000);
    assert_eq!(oracle.published_at, clock.unix_timestamp);

    let attacker = Keypair::new();
    let before = account_data(&fx.svm, fx.oracle);
    let unauthorized = send(
        &mut fx.svm,
        &publisher,
        &[&publisher, &attacker],
        refresh_oracle_ix(fx.market, fx.oracle, attacker.pubkey(), 125_000_000, 0),
    );
    assert!(
        unauthorized
            .as_ref()
            .is_err_and(|error| error.contains("Unauthorized")),
        "non-publisher update did not return Unauthorized: {unauthorized:?}"
    );
    assert_eq!(account_data(&fx.svm, fx.oracle), before);
}

#[test]
fn req_27_oracle_rejects_zero_over_max_and_confidence_over_one_percent_atomically() {
    let mut fx = boot();
    let ids = fx.ids();
    let publisher = fx.bootstrap.insecure_clone();
    let init = send(
        &mut fx.svm,
        &publisher,
        &[&publisher],
        init_market_ix(ids, publisher.pubkey(), InitLimits::default()),
    );
    assert!(init.is_ok(), "market setup failed: {init:?}");
    let before = account_data(&fx.svm, fx.oracle);

    for (price, confidence) in [(0, 0), (MAX_PRICE + 1, 0), (100_000, 1_001)] {
        let invalid = send(
            &mut fx.svm,
            &publisher,
            &[&publisher],
            refresh_oracle_ix(fx.market, fx.oracle, publisher.pubkey(), price, confidence),
        );
        assert!(
            invalid.is_err(),
            "invalid oracle observation accepted: {price}/{confidence}"
        );
        assert_eq!(account_data(&fx.svm, fx.oracle), before);
    }
}

#[test]
fn req_44_oracle_refresh_rejects_substituted_market_or_oracle() {
    let mut fx = boot();
    let ids = fx.ids();
    let publisher = fx.bootstrap.insecure_clone();
    let init = send(
        &mut fx.svm,
        &publisher,
        &[&publisher],
        init_market_ix(ids, publisher.pubkey(), InitLimits::default()),
    );
    assert!(init.is_ok(), "market setup failed: {init:?}");
    let before = account_data(&fx.svm, fx.oracle);

    for account_index in [1, 2] {
        let mut ix = refresh_oracle_ix(fx.market, fx.oracle, publisher.pubkey(), 125_000_000, 0);
        ix.accounts[account_index].pubkey = Pubkey::new_unique();
        let result = send(&mut fx.svm, &publisher, &[&publisher], ix);
        assert!(result.is_err(), "substituted oracle relation accepted");
        assert_eq!(account_data(&fx.svm, fx.oracle), before);
    }
}
