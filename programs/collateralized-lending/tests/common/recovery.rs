#![allow(dead_code)]

use super::{loans::*, market::*};
use anchor_lang::AnchorSerialize;
use collateralized_lending::TermsV1;
use solana_instruction::{AccountMeta, Instruction};
use solana_keypair::Keypair;
use solana_signer::Signer;

pub const COLLATERAL_AMOUNT: u64 = 100_000_000;
pub const PRINCIPAL: u64 = 5_625_000_000;
pub const INTEREST: u64 = PRINCIPAL / 100;
pub const FEE: u64 = PRINCIPAL / 200;
pub const VAULT_DONATION: u64 = 7;
pub const LENDER_ALLOCATION: u64 = PRINCIPAL + INTEREST;
pub const BORROWER_SURPLUS: u64 = 17;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryAction {
    Refund,
    Repay,
    ClaimRepay,
    ClaimProceeds,
    ClaimSurplus,
}

use LoanStateBytes::*;
use RecoveryAction::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryActor {
    Borrower,
    Lender,
    Outsider,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountSubstitution {
    None,
    Destination,
    UsdcVault,
    UsdcProgram,
    VaultAuthority,
    UsdcMint,
    CollateralVaultOrMarket,
}

#[derive(Debug, PartialEq, Eq)]
pub struct RecoveryBalances {
    pub collateral_vault: u64,
    pub usdc_vault: u64,
    pub borrower_usdc: u64,
    pub borrower_collateral: u64,
    pub lender_usdc: u64,
    pub treasury_usdc: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub struct RecoverySnapshot {
    loan_and_vaults: Vec<Option<solana_account::Account>>,
    pub other_accounts: Vec<Option<solana_account::Account>>,
}

pub struct RecoveryFixture {
    pub svm: litesvm::LiteSVM,
    pub ids: Ids,
    pub admin: Keypair,
    pub borrower: Keypair,
    pub lender: Keypair,
    pub borrower_collateral_source: Pubkey,
    pub lender_usdc_source: Pubkey,
    pub loan: Pubkey,
    pub vault_authority: Pubkey,
    pub collateral_vault: Pubkey,
    pub usdc_vault: Pubkey,
    pub receipt: Pubkey,
    pub receipt_ata: Pubkey,
    pub borrower_usdc_ata: Pubkey,
    pub borrower_collateral_ata: Pubkey,
    pub lender_usdc_ata: Pubkey,
    pub treasury: Pubkey,
    pub treasury_usdc_ata: Pubkey,
    pub deadline: i64,
    borrower_receipt_account: Option<Pubkey>,
}

impl RecoveryFixture {
    pub fn new(state: LoanStateBytes, fee: u64) -> Self {
        Self::originate(state, fee, false)
    }

    pub fn originate(state: LoanStateBytes, fee: u64, borrower_is_treasury: bool) -> Self {
        let LoanFixture {
            fx:
                Fixture {
                    mut svm,
                    bootstrap: admin,
                    ..
                },
            ids,
            borrower: mut borrower_signer,
            lender: lender_signer,
            borrower_source: mut borrower_collateral_source,
            lender_source: lender_usdc_source,
        } = setup();
        let treasury = admin.pubkey();
        if borrower_is_treasury {
            borrower_signer = admin.insecure_clone();
            borrower_collateral_source = create_token_account(
                &mut svm,
                &admin,
                &ids.collateral_mint,
                &treasury,
                TOKEN_2022_PROGRAM,
            );
            mint_to(
                &mut svm,
                &admin,
                &ids.collateral_mint,
                &borrower_collateral_source,
                &admin,
                COLLATERAL_AMOUNT,
                TOKEN_2022_PROGRAM,
            );
        }
        let borrower = borrower_signer.pubkey();
        let lender = lender_signer.pubkey();
        let (request, _) = request_pda(ids.market, 0);
        let (loan, _, vault_authority, _, collateral_vault, _, usdc_vault, _, receipt, _) =
            loan_pdas(request);
        let receipt_ata = ata_address(&lender, &receipt, &CLASSIC_TOKEN_PROGRAM);
        let borrower_usdc_ata = ata_address(&borrower, &ids.usdc_mint, &CLASSIC_TOKEN_PROGRAM);
        let borrower_collateral_ata =
            ata_address(&borrower, &ids.collateral_mint, &TOKEN_2022_PROGRAM);
        let lender_usdc_ata = ata_address(&lender, &ids.usdc_mint, &CLASSIC_TOKEN_PROGRAM);
        let treasury_usdc_ata = ata_address(&treasury, &ids.usdc_mint, &CLASSIC_TOKEN_PROGRAM);
        let terms = TermsV1 {
            version: 1,
            collateral_amount: COLLATERAL_AMOUNT,
            principal: PRINCIPAL,
            term_rate_bps: 100,
            interest: INTEREST,
            fee_bps: if fee == 0 { 0 } else { 50 },
            fee,
            duration_seconds: 3600,
            repayment_total: PRINCIPAL + INTEREST + fee,
        };
        send(
            &mut svm,
            &admin,
            &[&admin],
            set_market_params_ix(ids.market, treasury, terms.fee_bps, 5000, 1000, false),
        )
        .unwrap();
        for instruction in [
            create_request_ix(ids, borrower, 0, COLLATERAL_AMOUNT, PRINCIPAL, 100, 3600),
            accept_and_deposit_ix(
                ids,
                borrower,
                request,
                loan,
                collateral_vault,
                vault_authority,
                borrower_collateral_source,
                &terms,
            ),
        ] {
            send(&mut svm, &borrower_signer, &[&borrower_signer], instruction).unwrap();
        }
        if state != Accepted {
            send(
                &mut svm,
                &lender_signer,
                &[&lender_signer],
                fund_loan_ix(
                    ids,
                    lender,
                    request,
                    loan,
                    collateral_vault,
                    vault_authority,
                    usdc_vault,
                    lender_usdc_source,
                    receipt,
                    receipt_ata,
                    &terms,
                ),
            )
            .unwrap();
        }
        if !matches!(state, Funded | Accepted) {
            send(
                &mut svm,
                &borrower_signer,
                &[&borrower_signer],
                draw_down_ix(
                    ids,
                    borrower,
                    loan,
                    collateral_vault,
                    usdc_vault,
                    vault_authority,
                    borrower_usdc_ata,
                    &terms,
                ),
            )
            .unwrap();
            mint_to(
                &mut svm,
                &admin,
                &ids.usdc_mint,
                &borrower_usdc_ata,
                &admin,
                INTEREST + fee,
                CLASSIC_TOKEN_PROGRAM,
            );
        }
        let mut record = read_loan(&svm, loan).unwrap();
        let deadline = record
            .maturity
            .or(record.draw_deadline)
            .unwrap_or(record.funding_deadline);
        if state == Liquidated {
            // IX-13 is a separate ticket. Seed its post-sale record and vault balances.
            record.state = Liquidated;
            record.lender_entitlement = LENDER_ALLOCATION;
            record.lender_resolved = false;
            record.surplus = BORROWER_SURPLUS;
            record.surplus_resolved = false;
            record.sale_proceeds = LENDER_ALLOCATION + BORROWER_SURPLUS + fee;
            record.fee_paid = fee;
            record.fee_resolved = true;
            record.collateral_resolved = true;
            let mut account = svm.get_account(&loan).unwrap();
            record.serialize(&mut &mut account.data[8..]).unwrap();
            svm.set_account(loan, account).unwrap();
            let mut account = svm.get_account(&collateral_vault).unwrap();
            account.data[64..72].copy_from_slice(&0u64.to_le_bytes());
            svm.set_account(collateral_vault, account).unwrap();
            mint_to(
                &mut svm,
                &admin,
                &ids.usdc_mint,
                &usdc_vault,
                &admin,
                LENDER_ALLOCATION + BORROWER_SURPLUS,
                CLASSIC_TOKEN_PROGRAM,
            );
        }
        for (mint, vault, program) in [
            (ids.collateral_mint, collateral_vault, TOKEN_2022_PROGRAM),
            (ids.usdc_mint, usdc_vault, CLASSIC_TOKEN_PROGRAM),
        ] {
            if svm.get_account(&vault).is_none() {
                continue;
            }
            mint_to(
                &mut svm,
                &admin,
                &mint,
                &vault,
                &admin,
                VAULT_DONATION,
                program,
            );
        }
        send(
            &mut svm,
            &admin,
            &[&admin],
            set_paused_ix(ids.market, treasury, true),
        )
        .unwrap();
        // Revoke the original collateral_vault mint vault_authority after origination.
        let mut mint = svm.get_account(&ids.collateral_mint).unwrap();
        mint.data[..36].fill(0);
        svm.set_account(ids.collateral_mint, mint).unwrap();
        Self {
            svm,
            ids,
            admin,
            borrower: borrower_signer,
            lender: lender_signer,
            borrower_collateral_source,
            lender_usdc_source,
            loan,
            vault_authority,
            collateral_vault,
            usdc_vault,
            receipt,
            receipt_ata,
            borrower_usdc_ata,
            borrower_collateral_ata,
            lender_usdc_ata,
            treasury,
            treasury_usdc_ata,
            deadline,
            borrower_receipt_account: None,
        }
    }

    pub fn transfer_receipt_to_borrower(&mut self) -> Pubkey {
        use anchor_spl::token::spl_token::instruction::transfer_checked;

        let svm = &mut self.svm;
        let borrower = self.borrower.pubkey();
        let lender = &self.lender;
        let recipient = create_token_account(
            svm,
            &self.admin,
            &self.receipt,
            &borrower,
            CLASSIC_TOKEN_PROGRAM,
        );
        let transfer = transfer_checked(
            &CLASSIC_TOKEN_PROGRAM,
            &self.receipt_ata,
            &self.receipt,
            &recipient,
            &lender.pubkey(),
            &[],
            1,
            0,
        )
        .unwrap();
        send(svm, lender, &[lender], transfer).unwrap();
        self.borrower_receipt_account = Some(recipient);
        recipient
    }

    fn recovery_instruction(&self, action: RecoveryAction, actor: Pubkey) -> Instruction {
        let ids = self.ids;
        let read = |key| AccountMeta::new_readonly(key, false);
        let write = |key| AccountMeta::new(key, false);
        let borrower = self.borrower.pubkey();
        let lender = self.lender.pubkey();
        let mut accounts = vec![
            AccountMeta::new(actor, true),
            read(ids.market),
            write(self.loan),
            write(self.usdc_vault),
            read(ids.usdc_mint),
            read(CLASSIC_TOKEN_PROGRAM),
            read(self.vault_authority),
            read(anchor_lang::system_program::ID),
            read(anchor_spl::associated_token::ID),
        ];
        if matches!(action, Refund | Repay) {
            accounts.extend([
                write(self.collateral_vault),
                read(ids.collateral_mint),
                read(TOKEN_2022_PROGRAM),
                write(self.borrower_collateral_ata),
            ]);
        }
        let name = match action {
            Refund => {
                accounts.extend([read(borrower), read(lender), write(self.lender_usdc_ata)]);
                "refund_expired"
            }
            Repay => {
                accounts.extend([
                    write(self.borrower_usdc_ata),
                    read(self.treasury),
                    write(self.treasury_usdc_ata),
                ]);
                "repay"
            }
            ClaimRepay | ClaimProceeds => {
                accounts.push(write(self.lender_usdc_ata));
                if action == ClaimRepay {
                    "claim_repay"
                } else {
                    "claim_proceeds"
                }
            }
            ClaimSurplus => {
                accounts.push(write(self.borrower_usdc_ata));
                "claim_surplus"
            }
        };
        instruction(name, accounts, &[])
    }

    pub fn attempt(
        &mut self,
        action: RecoveryAction,
        actor: RecoveryActor,
        deadline_offset: i64,
        substitution: AccountSubstitution,
    ) -> Result<(), String> {
        use AccountSubstitution::*;

        let signer = match actor {
            RecoveryActor::Borrower => &self.borrower,
            RecoveryActor::Lender => &self.lender,
            RecoveryActor::Outsider => &self.admin,
        };
        let mut instruction = self.recovery_instruction(action, signer.pubkey());
        const MARKET_ACCOUNT: usize = 1;
        const USDC_VAULT_ACCOUNT: usize = 3;
        const USDC_MINT_ACCOUNT: usize = 4;
        const USDC_PROGRAM_ACCOUNT: usize = 5;
        const VAULT_AUTHORITY_ACCOUNT: usize = 6;
        const COLLATERAL_VAULT_ACCOUNT: usize = 9;
        match substitution {
            Destination => {
                instruction.accounts.last_mut().unwrap().pubkey = self.lender_usdc_source
            }
            UsdcVault => instruction.accounts[USDC_VAULT_ACCOUNT].pubkey = self.lender_usdc_source,
            UsdcProgram => instruction.accounts[USDC_PROGRAM_ACCOUNT].pubkey = TOKEN_2022_PROGRAM,
            VaultAuthority => instruction.accounts[VAULT_AUTHORITY_ACCOUNT].pubkey = self.treasury,
            UsdcMint => instruction.accounts[USDC_MINT_ACCOUNT].pubkey = self.ids.collateral_mint,
            CollateralVaultOrMarket if matches!(action, Refund | Repay) => {
                instruction.accounts[COLLATERAL_VAULT_ACCOUNT].pubkey =
                    self.borrower_collateral_source
            }
            CollateralVaultOrMarket => {
                instruction.accounts[MARKET_ACCOUNT].pubkey = self.ids.oracle
            }
            None => {}
        }
        let mut clock = read_clock(&self.svm);
        clock.unix_timestamp = self.deadline + deadline_offset;
        set_clock(&mut self.svm, &clock);
        send(&mut self.svm, signer, &[signer], instruction)
    }

    pub fn state(&self) -> LoanBytes {
        read_loan(&self.svm, self.loan).unwrap()
    }

    pub fn balances(&self) -> RecoveryBalances {
        let balance = |address| {
            self.svm
                .get_account(&address)
                .map_or(0, |_| token_balance(&self.svm, &address))
        };
        RecoveryBalances {
            collateral_vault: balance(self.collateral_vault),
            usdc_vault: balance(self.usdc_vault),
            borrower_usdc: balance(self.borrower_usdc_ata),
            borrower_collateral: balance(self.borrower_collateral_ata),
            lender_usdc: balance(self.lender_usdc_ata),
            treasury_usdc: balance(self.treasury_usdc_ata),
        }
    }

    pub fn snapshot(&self) -> RecoverySnapshot {
        let loan_and_vaults = [
            self.loan,
            self.collateral_vault,
            self.usdc_vault,
            self.borrower_usdc_ata,
            self.borrower_collateral_ata,
            self.lender_usdc_ata,
            self.treasury_usdc_ata,
        ];
        let other_accounts = [
            self.lender_usdc_source,
            self.borrower_collateral_source,
            self.ids.market,
            self.ids.oracle,
            self.ids.collateral_mint,
            self.ids.usdc_mint,
            self.receipt,
            self.receipt_ata,
            self.borrower_receipt_account.unwrap_or(self.receipt_ata),
        ];
        let accounts = |keys: &[Pubkey]| keys.iter().map(|key| self.svm.get_account(key)).collect();
        RecoverySnapshot {
            loan_and_vaults: accounts(&loan_and_vaults),
            other_accounts: accounts(&other_accounts),
        }
    }

    pub fn reject(
        &mut self,
        action: RecoveryAction,
        actor: RecoveryActor,
        deadline_offset: i64,
        substitution: AccountSubstitution,
        error: &str,
    ) {
        let before = self.snapshot();
        let result = self.attempt(action, actor, deadline_offset, substitution);
        assert!(
            result.as_ref().is_err_and(|e| e.contains(error)),
            "{action:?}: {result:?}"
        );
        assert_eq!(self.snapshot(), before);
    }
}
