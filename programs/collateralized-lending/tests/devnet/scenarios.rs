use super::{chain::Chain, profile::*};
use crate::common::{loans::*, market::*};
use anchor_lang::AccountDeserialize;
use collateralized_lending::{Loan, LoanState, TermsV1};
use solana_instruction::{AccountMeta, Instruction};
use solana_signer::Signer;
use spl_token_2022_interface::instruction as token;

const TERMS: TermsV1 = TermsV1 {
    version: 1,
    collateral_amount: 100_000_000,
    principal: 100_000_000,
    term_rate_bps: 100,
    interest: 1_000_000,
    fee_bps: 50,
    fee: 500_000,
    duration_seconds: 60,
    repayment_total: 101_500_000,
};
const LENDER_DUE: u64 = TERMS.principal + TERMS.interest;

pub struct Position<'a> {
    profile: &'a Profile,
    pub id: u64,
    request: Pubkey,
    pub loan: Pubkey,
    authority: Pubkey,
    collateral: Pubkey,
    usdc: Pubkey,
    receipt: Pubkey,
    borrower: Pubkey,
    lender: Pubkey,
    borrower_collateral: Pubkey,
    borrower_usdc: Pubkey,
    lender_usdc: Pubkey,
    treasury: Pubkey,
    treasury_usdc: Pubkey,
}

impl<'a> Position<'a> {
    pub fn new(profile: &'a Profile, id: u64) -> Self {
        let ids = profile.ids;
        let request = request_pda(ids.market, id).0;
        let (loan, _, authority, _, collateral, _, usdc, _, receipt, _) = loan_pdas(request);
        let borrower = profile.borrower.pubkey();
        let lender = profile.lender.pubkey();
        let treasury = profile.operator.pubkey();
        let usdc_ata = |wallet| ata_address(&wallet, &ids.usdc_mint, &CLASSIC_TOKEN_PROGRAM);
        Self {
            profile,
            id,
            request,
            loan,
            authority,
            collateral,
            usdc,
            receipt,
            borrower,
            lender,
            treasury,
            borrower_collateral: ata_address(&borrower, &ids.collateral_mint, &TOKEN_2022_PROGRAM),
            borrower_usdc: usdc_ata(borrower),
            lender_usdc: usdc_ata(lender),
            treasury_usdc: usdc_ata(treasury),
        }
    }

    pub fn originate(profile: &'a Profile, chain: &mut Chain, draw: bool) -> Self {
        let position = Self::new(profile, profile.market(chain).request_seq);
        position.fund(chain);
        let p = &position;
        let ids = profile.ids;
        if draw {
            let before = balance(chain, p.borrower_usdc);
            chain.send(
                "draw down",
                &[&profile.borrower],
                &[draw_down_ix(
                    ids,
                    p.borrower,
                    p.loan,
                    p.collateral,
                    p.usdc,
                    p.authority,
                    p.borrower_usdc,
                    &TERMS,
                )],
            );
            let state = p.state(chain);
            assert_eq!(state.state, LoanState::Active);
            assert_eq!(state.maturity.unwrap(), state.drawn_at.unwrap() + 60);
            assert_eq!(balance(chain, p.borrower_usdc) - before, TERMS.principal);
        }
        position
    }

    pub fn fund(&self, chain: &mut Chain) {
        let p = self;
        let profile = self.profile;
        let ids = profile.ids;
        println!("request_id={} loan={}", p.id, p.loan);
        if p.has_loan(chain) && p.read_loan(chain).state == LoanState::Funded {
            return;
        }
        profile.price(chain, INITIAL_PRICE);
        if chain.account(p.request).is_none() {
            assert_eq!(
                profile.market(chain).request_seq,
                p.id,
                "pending request no longer available"
            );
            chain.send(
                "create request",
                &[&profile.borrower],
                &[create_request_ix(
                    ids,
                    p.borrower,
                    p.id,
                    TERMS.collateral_amount,
                    TERMS.principal,
                    TERMS.term_rate_bps,
                    TERMS.duration_seconds,
                )],
            );
        }
        if !p.has_loan(chain) {
            chain.send(
                "accept and deposit",
                &[&profile.borrower],
                &[accept_and_deposit_ix(
                    ids,
                    p.borrower,
                    p.request,
                    p.loan,
                    p.collateral,
                    p.authority,
                    p.borrower_collateral,
                    &TERMS,
                )],
            );
        }
        assert_eq!(p.read_loan(chain).state, LoanState::Accepted);
        let receipt_ata = ata_address(&p.lender, &p.receipt, &CLASSIC_TOKEN_PROGRAM);
        chain.send(
            "fund loan",
            &[&profile.lender],
            &[fund_loan_ix(
                ids,
                p.lender,
                p.request,
                p.loan,
                p.collateral,
                p.authority,
                p.usdc,
                p.lender_usdc,
                p.receipt,
                receipt_ata,
                &TERMS,
            )],
        );
        assert_eq!(balance(chain, receipt_ata), 1);
        assert_eq!(p.state(chain).state, LoanState::Funded);
    }

    fn has_loan(&self, chain: &Chain) -> bool {
        chain
            .account(self.loan)
            .is_some_and(|account| account.owner == LENDING_ID)
    }

    fn read_loan(&self, chain: &Chain) -> Loan {
        let account = chain.account(self.loan).expect("loan exists");
        assert_eq!(account.owner, LENDING_ID);
        let loan = Loan::try_deserialize(&mut account.data.as_slice()).unwrap();
        assert_eq!(loan.borrower, self.borrower);

        assert_eq!(loan.terms, TERMS);
        loan
    }

    pub fn state(&self, chain: &Chain) -> Loan {
        let loan = self.read_loan(chain);
        assert_eq!(loan.original_lender, Some(self.lender));
        loan
    }

    fn custody(&self, actor: Pubkey) -> Vec<AccountMeta> {
        let ids = self.profile.ids;
        let mut accounts = vec![
            AccountMeta::new(actor, true),
            read(ids.market),
            write(self.loan),
            write(self.usdc),
            read(ids.usdc_mint),
            read(CLASSIC_TOKEN_PROGRAM),
            read(self.authority),
        ];
        accounts.extend(system_accounts());
        accounts
    }

    fn with_collateral(&self, actor: Pubkey) -> Vec<AccountMeta> {
        let mut accounts = self.custody(actor);
        accounts.extend([
            write(self.collateral),
            read(self.profile.ids.collateral_mint),
            read(TOKEN_2022_PROGRAM),
            write(self.borrower_collateral),
        ]);
        accounts
    }

    fn claim(&self, name: &str, actor: Pubkey, ata: Pubkey) -> Instruction {
        let mut accounts = self.custody(actor);
        accounts.push(write(ata));
        instruction(name, accounts, &[])
    }

    pub fn repay(&self, chain: &mut Chain) {
        let mut accounts = self.with_collateral(self.borrower);
        accounts.extend([
            write(self.borrower_usdc),
            read(self.treasury),
            write(self.treasury_usdc),
        ]);
        let before = [
            self.borrower_usdc,
            self.borrower_collateral,
            self.treasury_usdc,
            self.lender_usdc,
        ]
        .map(|address| balance(chain, address));
        chain.send(
            "repay",
            &[&self.profile.borrower],
            &[instruction("repay", accounts, &[])],
        );
        assert_eq!(self.state(chain).state, LoanState::Repaid);
        chain.send(
            "claim repayment",
            &[&self.profile.lender],
            &[self.claim("claim_repay", self.lender, self.lender_usdc)],
        );
        assert_eq!(
            balance(chain, self.borrower_usdc),
            before[0] - TERMS.repayment_total
        );
        assert_eq!(
            balance(chain, self.borrower_collateral),
            before[1] + TERMS.collateral_amount
        );
        assert_eq!(balance(chain, self.treasury_usdc), before[2] + TERMS.fee);
        assert_eq!(balance(chain, self.lender_usdc), before[3] + LENDER_DUE);
        self.close(chain);
    }

    pub fn refund(&self, chain: &mut Chain) {
        if [self.request, self.loan, self.collateral, self.usdc]
            .into_iter()
            .all(|address| chain.account(address).is_none())
            && chain.account(self.receipt).is_some()
        {
            return;
        }
        if !self.has_loan(chain) || self.read_loan(chain).state == LoanState::Accepted {
            self.fund(chain);
        }
        let loan = self.state(chain);
        if loan.state == LoanState::Funded {
            let deadline = loan.draw_deadline.unwrap();
            assert!(
                chain.now() >= deadline,
                "refund eligible at chain Unix time {deadline}"
            );
            let before =
                [self.lender_usdc, self.borrower_collateral].map(|address| balance(chain, address));
            let mut accounts = self.with_collateral(self.lender);
            accounts.extend([
                read(self.borrower),
                read(self.lender),
                write(self.lender_usdc),
            ]);
            chain.send(
                "refund undrawn loan",
                &[&self.profile.lender],
                &[instruction("refund_expired", accounts, &[])],
            );
            assert_eq!(
                balance(chain, self.lender_usdc),
                before[0] + TERMS.principal
            );
            assert_eq!(
                balance(chain, self.borrower_collateral),
                before[1] + TERMS.collateral_amount
            );
        }
        assert_eq!(self.state(chain).state, LoanState::Refunded);
        self.close(chain);
    }

    pub fn liquidate(&self, chain: &mut Chain) {
        let ids = self.profile.ids;
        let maturity = self.state(chain).maturity.unwrap();
        chain.advance_to(maturity + 1);
        chain.send(
            "mark default after maturity",
            &[&self.profile.operator],
            &[instruction(
                "mark_default",
                vec![
                    AccountMeta::new_readonly(self.treasury, true),
                    read(ids.market),
                    write(self.loan),
                ],
                &[],
            )],
        );
        assert_eq!(self.state(chain).state, LoanState::Defaulted);

        const PRICE: u64 = 120_000_000;
        const PROCEEDS: u64 = TERMS.collateral_amount * PRICE / 1_000_000;
        const SURPLUS: u64 = PROCEEDS - LENDER_DUE - TERMS.fee;
        self.profile.price(chain, PRICE);
        let before = [
            ids.collateral_reserve,
            ids.usdc_reserve,
            self.treasury_usdc,
            self.lender_usdc,
            self.borrower_usdc,
        ]
        .map(|address| balance(chain, address));
        let mut accounts = self.custody(self.lender);
        accounts.extend([
            read(ids.oracle),
            write(self.collateral),
            read(ids.collateral_mint),
            read(TOKEN_2022_PROGRAM),
            read(test_swap::ID),
            read(ids.venue),
            read(ids.venue_authority),
            write(ids.collateral_reserve),
            write(ids.usdc_reserve),
            read(self.treasury),
            write(self.treasury_usdc),
        ]);
        chain.send(
            "settle default through venue",
            &[&self.profile.lender],
            &[instruction(
                "settle_default",
                accounts,
                &PROCEEDS.to_le_bytes(),
            )],
        );
        let loan = self.state(chain);
        assert_eq!(loan.state, LoanState::Liquidated);
        assert_eq!(
            [
                loan.sale_proceeds,
                loan.lender_entitlement,
                loan.fee_paid,
                loan.surplus
            ],
            [PROCEEDS, LENDER_DUE, TERMS.fee, SURPLUS]
        );
        assert_eq!(
            balance(chain, ids.collateral_reserve),
            before[0] + TERMS.collateral_amount
        );
        assert_eq!(balance(chain, ids.usdc_reserve), before[1] - PROCEEDS);
        assert_eq!(balance(chain, self.treasury_usdc), before[2] + TERMS.fee);
        chain.send(
            "claim recovery",
            &[&self.profile.lender],
            &[self.claim("claim_proceeds", self.lender, self.lender_usdc)],
        );
        assert_eq!(self.state(chain).state, LoanState::Liquidated);
        chain.send(
            "claim surplus",
            &[&self.profile.borrower],
            &[self.claim("claim_surplus", self.borrower, self.borrower_usdc)],
        );
        assert_eq!(balance(chain, self.lender_usdc), before[3] + LENDER_DUE);
        assert_eq!(balance(chain, self.borrower_usdc), before[4] + SURPLUS);
        assert_eq!(self.state(chain).state, LoanState::Settled);

        let donation = token::mint_to(
            &CLASSIC_TOKEN_PROGRAM,
            &ids.usdc_mint,
            &self.usdc,
            &self.treasury,
            &[],
            7,
        )
        .unwrap();
        chain.send(
            "donate seven base units for cleanup sweep",
            &[&self.profile.operator],
            &[donation],
        );
        self.close(chain);
    }

    fn close(&self, chain: &mut Chain) {
        let ids = self.profile.ids;
        let accounts_to_close = [self.request, self.loan, self.collateral, self.usdc];
        let rent = accounts_to_close.map(|address| chain.account(address).unwrap().lamports);
        let wallet_balance = |chain: &Chain, address| chain.account(address).unwrap().lamports;
        let before_lamports = [
            wallet_balance(chain, self.borrower),
            wallet_balance(chain, self.lender),
        ];
        let before_collateral = balance(chain, self.borrower_collateral);
        let before_usdc = balance(chain, self.borrower_usdc);
        let swept_collateral = balance(chain, self.collateral);
        let swept_usdc = balance(chain, self.usdc);
        let mut accounts = vec![
            AccountMeta::new(self.treasury, true),
            read(ids.market),
            write(self.request),
            write(self.borrower),
        ];
        accounts.extend(system_accounts());
        accounts.extend([
            write(self.loan),
            write(self.borrower),
            read(self.borrower),
            read(self.authority),
            write(self.collateral),
            read(ids.collateral_mint),
            read(TOKEN_2022_PROGRAM),
            write(self.borrower_collateral),
            write(self.borrower),
            write(self.usdc),
            read(ids.usdc_mint),
            read(CLASSIC_TOKEN_PROGRAM),
            write(self.borrower_usdc),
            write(self.lender),
        ]);
        chain.send(
            "sweep and close resolved position",
            &[&self.profile.operator],
            &[instruction("close_resolved", accounts, &[])],
        );
        assert!(accounts_to_close
            .into_iter()
            .all(|address| chain.account(address).is_none()));
        assert!(chain.account(self.receipt).is_some());
        assert_eq!(
            balance(chain, self.borrower_collateral),
            before_collateral + swept_collateral
        );
        assert_eq!(balance(chain, self.borrower_usdc), before_usdc + swept_usdc);
        assert_eq!(
            wallet_balance(chain, self.borrower),
            before_lamports[0] + rent[..3].iter().sum::<u64>()
        );
        assert_eq!(
            wallet_balance(chain, self.lender),
            before_lamports[1] + rent[3]
        );
    }
}
