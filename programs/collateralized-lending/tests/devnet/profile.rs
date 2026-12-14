use super::chain::Chain;
use crate::common::{loans::*, market::*};
use anchor_lang::solana_program::program_pack::Pack;
use anchor_lang::{system_program, AccountDeserialize};
use anchor_spl::associated_token::{self, spl_associated_token_account::instruction as ata};
use collateralized_lending::{Market, TestOracle};
use serde_json::{json, Value};
use solana_instruction::AccountMeta;
use solana_keypair::Keypair;
use solana_signer::Signer;
use spl_token_2022_interface::{instruction as token, state::Mint};

pub struct Profile {
    pub operator: Keypair,
    pub borrower: Keypair,
    pub lender: Keypair,
    pub spcx: Keypair,
    pub usdc: Keypair,
    pub ids: Ids,
}

impl Profile {
    pub fn new(
        operator: Keypair,
        borrower: Keypair,
        lender: Keypair,
        spcx: Keypair,
        usdc: Keypair,
    ) -> Self {
        let market =
            Pubkey::find_program_address(&[MARKET_SEED, &MARKET_ID.to_le_bytes()], &LENDING_ID).0;
        let oracle = Pubkey::find_program_address(&[ORACLE_SEED, market.as_ref()], &LENDING_ID).0;
        let venue = Pubkey::find_program_address(
            &[test_swap::VENUE_SEED, &VENUE_ID.to_le_bytes()],
            &test_swap::ID,
        )
        .0;
        let venue_pda =
            |seed| Pubkey::find_program_address(&[seed, venue.as_ref()], &test_swap::ID).0;
        let ids = Ids {
            market,
            oracle,
            venue,
            collateral_mint: spcx.pubkey(),
            usdc_mint: usdc.pubkey(),
            venue_authority: venue_pda(test_swap::VENUE_AUTHORITY_SEED),
            collateral_reserve: venue_pda(test_swap::COLLATERAL_RESERVE_SEED),
            usdc_reserve: venue_pda(test_swap::USDC_RESERVE_SEED),
        };
        Self {
            operator,
            borrower,
            lender,
            spcx,
            usdc,
            ids,
        }
    }

    pub fn setup(&self, chain: &mut Chain) {
        let admin = self.operator.pubkey();
        let ids = self.ids;
        for (mint, program) in [
            (&self.spcx, TOKEN_2022_PROGRAM),
            (&self.usdc, CLASSIC_TOKEN_PROGRAM),
        ] {
            let address = mint.pubkey();
            if chain.account(address).is_none() {
                let create = solana_system_interface::instruction::create_account(
                    &admin,
                    &address,
                    chain.rent(Mint::LEN),
                    Mint::LEN as u64,
                    &program,
                );
                let init =
                    token::initialize_mint2(&program, &address, &admin, None, DECIMALS).unwrap();
                chain.send("create mock mint", &[&self.operator, mint], &[create, init]);
            }
            let account = chain.account(address).unwrap();
            assert_eq!(account.owner, program);
            let config =
                Mint::unpack(&account.data).expect("six-decimal mock mint without extensions");
            assert_eq!(config.decimals, DECIMALS);
            assert_eq!(Option::<Pubkey>::from(config.mint_authority), Some(admin));
            assert_eq!(Option::<Pubkey>::from(config.freeze_authority), None);
        }
        if chain.account(ids.venue).is_none() {
            let mut ix = instruction(
                "init_venue",
                vec![
                    AccountMeta::new(admin, true),
                    AccountMeta::new(admin, true),
                    write(ids.venue),
                    read(ids.venue_authority),
                    write(ids.collateral_reserve),
                    write(ids.usdc_reserve),
                    read(ids.collateral_mint),
                    read(ids.usdc_mint),
                    read(TOKEN_2022_PROGRAM),
                    read(CLASSIC_TOKEN_PROGRAM),
                    read(system_program::ID),
                    read(RENT_SYSVAR),
                ],
                &VENUE_ID.to_le_bytes(),
            );
            ix.program_id = test_swap::ID;
            chain.send("initialize venue", &[&self.operator], &[ix]);
        }
        if chain.account(ids.market).is_none() {
            chain.send(
                "initialize market",
                &[&self.operator],
                &[init_market_ix(ids, admin, InitLimits::default())],
            );
        }
        let market = self.market(chain);
        assert_eq!(market.schema_version, 1);
        assert_eq!(market.market_id, MARKET_ID);
        assert_eq!(
            [
                market.admin,
                market.mock_issuer,
                market.oracle_publisher,
                market.treasury_wallet
            ],
            [admin; 4]
        );
        assert_eq!(
            [
                market.collateral_mint,
                market.usdc_mint,
                market.oracle,
                market.swap_program,
                market.venue
            ],
            [
                ids.collateral_mint,
                ids.usdc_mint,
                ids.oracle,
                test_swap::ID,
                ids.venue
            ]
        );
        assert_eq!(
            [
                market.fee_bps,
                market.max_ltv_bps,
                market.volatility_buffer_bps
            ],
            [INITIAL_FEE_BPS, INITIAL_LTV_BPS, INITIAL_BUFFER_BPS]
        );
        assert!(!market.paused);
        self.price(chain, INITIAL_PRICE);
        self.stock_reserve(
            chain,
            ids.collateral_mint,
            TOKEN_2022_PROGRAM,
            ids.collateral_reserve,
            1_000_000_000,
        );
        self.stock_reserve(
            chain,
            ids.usdc_mint,
            CLASSIC_TOKEN_PROGRAM,
            ids.usdc_reserve,
            100_000_000_000,
        );
        self.fund_actors(chain);
    }

    pub fn market(&self, chain: &Chain) -> Market {
        let account = chain.account(self.ids.market).unwrap();
        assert_eq!(account.owner, LENDING_ID);
        Market::try_deserialize(&mut account.data.as_slice()).unwrap()
    }

    pub fn price(&self, chain: &mut Chain, price: u64) {
        let mut venue_ix = instruction(
            "set_price",
            vec![
                AccountMeta::new_readonly(self.operator.pubkey(), true),
                write(self.ids.venue),
            ],
            &price.to_le_bytes(),
        );
        venue_ix.program_id = test_swap::ID;
        let oracle_ix = refresh_oracle_ix(
            self.ids.market,
            self.ids.oracle,
            self.operator.pubkey(),
            price,
            0,
        );
        chain.send(
            "publish oracle and venue price",
            &[&self.operator],
            &[venue_ix, oracle_ix],
        );
        let oracle = chain.account(self.ids.oracle).unwrap();
        assert_eq!(oracle.owner, LENDING_ID);
        let oracle = TestOracle::try_deserialize(&mut oracle.data.as_slice()).unwrap();
        assert_eq!(oracle.price_units, price);
        let venue = chain.account(self.ids.venue).unwrap();
        assert_eq!(venue.owner, test_swap::ID);
        let venue = test_swap::TestVenue::try_deserialize(&mut venue.data.as_slice()).unwrap();
        assert_eq!(venue.price_units, price);
        assert_eq!(venue.operator, self.operator.pubkey());
        assert_eq!(
            [
                venue.collateral_mint,
                venue.usdc_mint,
                venue.collateral_reserve,
                venue.usdc_reserve,
                venue.authority
            ],
            [
                self.ids.collateral_mint,
                self.ids.usdc_mint,
                self.ids.collateral_reserve,
                self.ids.usdc_reserve,
                self.ids.venue_authority
            ]
        );
    }

    fn stock_reserve(
        &self,
        chain: &mut Chain,
        mint: Pubkey,
        program: Pubkey,
        reserve: Pubkey,
        target: u64,
    ) {
        let amount = target.saturating_sub(balance(chain, reserve));
        if amount > 0 {
            let operator = self.operator.pubkey();
            let source = self.fund_ata(chain, operator, mint, program, amount);
            let transfer = token::transfer_checked(
                &program,
                &source,
                &mint,
                &reserve,
                &operator,
                &[],
                amount,
                DECIMALS,
            )
            .unwrap();
            chain.send("stock venue reserve", &[&self.operator], &[transfer]);
        }
        assert!(balance(chain, reserve) >= target);
    }

    pub fn fund_actors(&self, chain: &mut Chain) {
        for actor in [&self.borrower, &self.lender] {
            let address = actor.pubkey();
            let amount =
                100_000_000u64.saturating_sub(chain.account(address).map_or(0, |a| a.lamports));
            if amount > 0 {
                let transfer = solana_system_interface::instruction::transfer(
                    &self.operator.pubkey(),
                    &address,
                    amount,
                );
                chain.send(
                    "fund actor transaction fees and rent",
                    &[&self.operator],
                    &[transfer],
                );
            }
        }
        self.fund_ata(
            chain,
            self.borrower.pubkey(),
            self.ids.collateral_mint,
            TOKEN_2022_PROGRAM,
            1_000_000_000,
        );
        self.fund_ata(
            chain,
            self.borrower.pubkey(),
            self.ids.usdc_mint,
            CLASSIC_TOKEN_PROGRAM,
            1_000_000_000,
        );
        self.fund_ata(
            chain,
            self.lender.pubkey(),
            self.ids.usdc_mint,
            CLASSIC_TOKEN_PROGRAM,
            10_000_000_000,
        );
    }

    fn fund_ata(
        &self,
        chain: &mut Chain,
        owner: Pubkey,
        mint: Pubkey,
        program: Pubkey,
        target: u64,
    ) -> Pubkey {
        let payer = self.operator.pubkey();
        let address = ata_address(&owner, &mint, &program);
        let amount = target.saturating_sub(balance(chain, address));
        if amount > 0 {
            let create =
                ata::create_associated_token_account_idempotent(&payer, &owner, &mint, &program);
            let mint_to = token::mint_to(&program, &mint, &address, &payer, &[], amount).unwrap();
            chain.send("fund mock token ATA", &[&self.operator], &[create, mint_to]);
        }
        address
    }

    pub fn manifest(&self, runtime: &Value) -> Value {
        let ids = self.ids;
        json!({
            "cluster": "devnet", "genesis_hash": super::chain::GENESIS, "rpc_runtime": runtime,
            "toolchain": {"rust":"1.98.1","agave_cli":"4.1.2","cargo_build_sbf":"4.1.0",
                "platform_tools":"v1.57","sbf_rust":"1.95.0","sbf_arch":"v3","litesvm":"0.16.0"},
            "programs": {"lending": LENDING_ID.to_string(), "test_swap": test_swap::ID.to_string()},
            "roles": {"bootstrap_admin_mock_issuer_oracle_publisher_venue_operator_treasury": self.operator.pubkey().to_string(),
                "borrower": self.borrower.pubkey().to_string(), "lender": self.lender.pubkey().to_string()},
            "mocks": {
                "Mock SPCX": {"mint":ids.collateral_mint.to_string(),"program":TOKEN_2022_PROGRAM.to_string(),"decimals":6},
                "Mock USDC": {"mint":ids.usdc_mint.to_string(),"program":CLASSIC_TOKEN_PROGRAM.to_string(),"decimals":6}
            },
            "market": {"schema_version":1,"id":MARKET_ID,"address":ids.market.to_string(),"oracle":ids.oracle.to_string()},
            "venue": {"schema_version":1,"id":VENUE_ID,"address":ids.venue.to_string(),"authority":ids.venue_authority.to_string(),
                "mock_spcx_reserve":ids.collateral_reserve.to_string(),"mock_usdc_reserve":ids.usdc_reserve.to_string()},
            "initial_config": {"price_units":INITIAL_PRICE,"confidence_units":0,"paused":false,
                "fee_bps":INITIAL_FEE_BPS,"ltv_bps":INITIAL_LTV_BPS,"volatility_buffer_bps":INITIAL_BUFFER_BPS,
                "min_duration_seconds":MIN_DURATION,"max_duration_seconds":MAX_DURATION,"min_principal":MIN_PRINCIPAL,
                "max_principal":MAX_PRINCIPAL,"max_collateral":MAX_COLLATERAL,"max_term_rate_bps":MAX_TERM_RATE_BPS,
                "max_fee_bps":MAX_FEE_BPS,"funding_window_seconds":FUNDING_WINDOW,"drawdown_window_seconds":DRAWDOWN_WINDOW,
                "oracle_max_age_seconds":MAX_ORACLE_AGE,"max_confidence_bps":MAX_CONFIDENCE_BPS,
                "max_price_units":MAX_PRICE,"min_proceeds_bps":LIQUIDATION_RATIO_BPS}
        })
    }
}

pub fn balance(chain: &Chain, address: Pubkey) -> u64 {
    chain.account(address).map_or(0, |account| {
        u64::from_le_bytes(account.data[64..72].try_into().unwrap())
    })
}

pub fn read(key: Pubkey) -> AccountMeta {
    AccountMeta::new_readonly(key, false)
}

pub fn write(key: Pubkey) -> AccountMeta {
    AccountMeta::new(key, false)
}

pub fn system_accounts() -> [AccountMeta; 2] {
    [read(system_program::ID), read(associated_token::ID)]
}

pub fn quote(
    chain: &Chain,
    program: Pubkey,
    market_address: Pubkey,
    collateral: u64,
    principal: u64,
    rate: u16,
    duration: u64,
) -> anchor_lang::Result<(collateralized_lending::TermsV1, u64)> {
    use anchor_lang::{error, require, require_keys_eq};
    use collateralized_lending::{
        buffered_value, current_price, eligible_limit, ltv_limit, quote_terms, raw_value,
        ErrorCode, QuoteBounds, MARKET_SCHEMA_VERSION, ORACLE_SCHEMA_VERSION,
    };
    let market = chain
        .account(market_address)
        .ok_or(error!(ErrorCode::InvalidAccount))?;
    require_keys_eq!(market.owner, program, ErrorCode::InvalidAccount);
    let market = Market::try_deserialize(&mut market.data.as_slice())?;
    require!(
        market.schema_version == MARKET_SCHEMA_VERSION,
        ErrorCode::InvalidAccount
    );
    let oracle = chain
        .account(market.oracle)
        .ok_or(error!(ErrorCode::OracleUnavailable))?;
    require_keys_eq!(oracle.owner, program, ErrorCode::OracleUnavailable);
    let oracle = TestOracle::try_deserialize(&mut oracle.data.as_slice())?;
    require!(
        oracle.schema_version == ORACLE_SCHEMA_VERSION,
        ErrorCode::OracleUnavailable
    );
    require_keys_eq!(
        oracle.publisher,
        market.oracle_publisher,
        ErrorCode::OracleUnavailable
    );
    let price = current_price(&market_address, &market, &oracle, chain.now())?;
    require!(
        collateral <= market.limits.max_collateral,
        ErrorCode::InvalidAmount
    );
    let terms = quote_terms(
        &QuoteBounds {
            min_principal: market.limits.min_principal,
            max_principal: market.limits.max_principal,
            min_duration_seconds: market.limits.min_duration_seconds,
            max_duration_seconds: market.limits.max_duration_seconds,
            max_term_rate_bps: market.limits.max_term_rate_bps,
        },
        collateral,
        principal,
        price,
        market.volatility_buffer_bps,
        market.max_ltv_bps,
        rate,
        market.fee_bps,
        duration,
    )?;
    let buffered = buffered_value(raw_value(collateral, price)?, market.volatility_buffer_bps)?;
    let limit = eligible_limit(
        ltv_limit(buffered, market.max_ltv_bps)?,
        market.limits.max_principal,
    );
    Ok((terms, limit))
}
