//! LiteSVM fixtures for the test-swap venue: program loading, mock mints
//! with the spec profile, funded token accounts, and venue instruction
//! builders. Token setup uses litesvm-token builders (classic SPL plus
//! Token-2022 via `token_program_id`). All helpers are free functions over
//! split borrows. Setup failures panic; behavioral assertions live in the
//! test files.
#![allow(dead_code)]

use anchor_lang::AccountDeserialize as _;
use litesvm::LiteSVM;
use solana_keypair::Keypair;
use solana_message::{AccountMeta, Instruction, Message, VersionedMessage};
use solana_pubkey::Pubkey;
use solana_signer::Signer;
use solana_transaction::versioned::VersionedTransaction;

pub use test_swap::TestVenue;

pub const CLASSIC_TOKEN: Pubkey =
    solana_pubkey::pubkey!("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");
pub const TOKEN_2022: Pubkey =
    solana_pubkey::pubkey!("TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb");
pub const SYSTEM_PROGRAM: Pubkey = solana_pubkey::pubkey!("11111111111111111111111111111111");
pub const SYSVAR_RENT: Pubkey =
    solana_pubkey::pubkey!("SysvarRent111111111111111111111111111111111");

pub const DECIMALS: u8 = 6;
pub const INITIAL_PRICE: u64 = 125_000_000;

/// Anchor discriminator for `global:<name>`.
pub fn ix_discriminator(name: &str) -> [u8; 8] {
    use sha2::{Digest, Sha256};
    let hash = Sha256::digest(format!("global:{name}").as_bytes());
    hash[..8].try_into().unwrap()
}

fn metas(entries: Vec<(&Pubkey, bool, bool)>) -> Vec<AccountMeta> {
    entries
        .into_iter()
        .map(|(k, s, w)| AccountMeta {
            pubkey: *k,
            is_signer: s,
            is_writable: w,
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub fn init_venue_ix(
    operator: &Pubkey,
    payer: &Pubkey,
    venue: &Pubkey,
    authority: &Pubkey,
    collateral_reserve: &Pubkey,
    usdc_reserve: &Pubkey,
    collateral_mint: &Pubkey,
    usdc_mint: &Pubkey,
    venue_id: u64,
) -> Instruction {
    let mut data = ix_discriminator("init_venue").to_vec();
    data.extend_from_slice(&venue_id.to_le_bytes());
    Instruction {
        program_id: test_swap::ID,
        accounts: metas(vec![
            (operator, true, true),
            (payer, true, true),
            (venue, false, true),
            (authority, false, false),
            (collateral_reserve, false, true),
            (usdc_reserve, false, true),
            (collateral_mint, false, false),
            (usdc_mint, false, false),
            (&TOKEN_2022, false, false),
            (&CLASSIC_TOKEN, false, false),
            (&SYSTEM_PROGRAM, false, false),
            (&SYSVAR_RENT, false, false),
        ]),
        data,
    }
}

pub fn set_price_ix(operator: &Pubkey, venue: &Pubkey, price_units: u64) -> Instruction {
    let mut data = ix_discriminator("set_price").to_vec();
    data.extend_from_slice(&price_units.to_le_bytes());
    Instruction {
        program_id: test_swap::ID,
        accounts: metas(vec![(operator, true, false), (venue, false, true)]),
        data,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn swap_ix(
    source_authority: &Pubkey,
    venue: &Pubkey,
    authority: &Pubkey,
    collateral_source: &Pubkey,
    usdc_destination: &Pubkey,
    collateral_reserve: &Pubkey,
    usdc_reserve: &Pubkey,
    collateral_mint: &Pubkey,
    usdc_mint: &Pubkey,
    collateral_units: u64,
    minimum_out: u64,
) -> Instruction {
    let mut data = ix_discriminator("swap").to_vec();
    data.extend_from_slice(&collateral_units.to_le_bytes());
    data.extend_from_slice(&minimum_out.to_le_bytes());
    Instruction {
        program_id: test_swap::ID,
        accounts: metas(vec![
            (source_authority, true, false),
            (venue, false, false),
            (authority, false, false),
            (collateral_source, false, true),
            (usdc_destination, false, true),
            (collateral_reserve, false, true),
            (usdc_reserve, false, true),
            (collateral_mint, false, false),
            (usdc_mint, false, false),
            (&TOKEN_2022, false, false),
            (&CLASSIC_TOKEN, false, false),
        ]),
        data,
    }
}

pub struct Fixture {
    pub svm: LiteSVM,
    pub payer: Keypair,
    pub operator: Keypair,
    pub user: Keypair,
    pub spcx_mint: Pubkey,
    pub usdc_mint: Pubkey,
}

#[allow(clippy::result_large_err)]
pub fn send(
    svm: &mut LiteSVM,
    signers: &[&Keypair],
    ix: Instruction,
) -> litesvm::types::TransactionResult {
    svm.expire_blockhash();
    let payer = signers[0].pubkey();
    let blockhash = svm.latest_blockhash();
    let msg = Message::new_with_blockhash(&[ix], Some(&payer), &blockhash);
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), signers).unwrap();
    svm.send_transaction(tx)
}

pub fn token_balance(svm: &LiteSVM, account: &Pubkey) -> u64 {
    let acc = svm
        .get_account(account)
        .unwrap_or_else(|| panic!("missing token account {account}"));
    // amount is u64 LE at offset 64 in both token layouts.
    assert!(acc.data.len() >= 72, "short token account data");
    u64::from_le_bytes(acc.data[64..72].try_into().unwrap())
}

pub fn read_venue(svm: &LiteSVM, venue: &Pubkey) -> TestVenue {
    let acc = svm
        .get_account(venue)
        .unwrap_or_else(|| panic!("missing venue {venue}"));
    TestVenue::try_deserialize(&mut &acc.data[..]).expect("venue deserializes")
}

pub fn venue_pdas(venue_id: u64) -> (Pubkey, u8, Pubkey, u8, Pubkey, u8, Pubkey, u8) {
    let (venue, vb) = Pubkey::find_program_address(
        &[b"venue".as_slice(), &venue_id.to_le_bytes()],
        &test_swap::ID,
    );
    let (authority, ab) = Pubkey::find_program_address(
        &[b"venue_authority".as_slice(), venue.as_ref()],
        &test_swap::ID,
    );
    let (collateral_reserve, cb) = Pubkey::find_program_address(
        &[b"collateral_reserve".as_slice(), venue.as_ref()],
        &test_swap::ID,
    );
    let (usdc_reserve, ub) = Pubkey::find_program_address(
        &[b"usdc_reserve".as_slice(), venue.as_ref()],
        &test_swap::ID,
    );
    (
        venue,
        vb,
        authority,
        ab,
        collateral_reserve,
        cb,
        usdc_reserve,
        ub,
    )
}

/// Fresh LiteSVM with the venue program loaded and both mock mints funded.
pub fn boot() -> Fixture {
    let mut svm = LiteSVM::new();
    let payer = Keypair::new();
    let operator = Keypair::new();
    let user = Keypair::new();
    svm.airdrop(&payer.pubkey(), 10_000_000_000)
        .expect("airdrop payer");
    svm.airdrop(&operator.pubkey(), 10_000_000_000)
        .expect("airdrop operator");
    svm.airdrop(&user.pubkey(), 10_000_000_000)
        .expect("airdrop user");
    // The SBF artifact must be built first (`anchor build`); its bytes are
    // embedded at compile time so a missing artifact fails loudly here.
    const PROGRAM_BYTES: &[u8] = include_bytes!("../../../../target/deploy/test_swap.so");
    svm.add_program(test_swap::ID, PROGRAM_BYTES)
        .unwrap_or_else(|e| panic!("load test_swap.so: {e:?}"));
    assert!(svm.get_account(&test_swap::ID).is_some());

    let op = operator.pubkey();
    let spcx_mint = create_mint(&mut svm, &payer, TOKEN_2022, DECIMALS, &op, None);
    let usdc_mint = create_mint(&mut svm, &payer, CLASSIC_TOKEN, DECIMALS, &op, None);
    Fixture {
        svm,
        payer,
        operator,
        user,
        spcx_mint,
        usdc_mint,
    }
}

pub fn create_mint(
    svm: &mut LiteSVM,
    payer: &Keypair,
    token_program: Pubkey,
    decimals: u8,
    mint_authority: &Pubkey,
    freeze_authority: Option<&Pubkey>,
) -> Pubkey {
    if token_program == TOKEN_2022 {
        let mint = Keypair::new();
        let lamports = svm.minimum_balance_for_rent_exemption(82);
        let ix1 = solana_system_interface::instruction::create_account(
            &payer.pubkey(),
            &mint.pubkey(),
            lamports,
            82,
            &token_program,
        );
        let ix2 = spl_token_2022_interface::instruction::initialize_mint(
            &token_program,
            &mint.pubkey(),
            mint_authority,
            freeze_authority,
            decimals,
        )
        .expect("initialize_mint");
        send(svm, &[payer, &mint], ix1).expect("create mint account");
        send(svm, &[payer], ix2).expect("init 2022 mint");
        return mint.pubkey();
    }
    let mut b = litesvm_token::CreateMint::new(svm, payer)
        .decimals(decimals)
        .authority(mint_authority)
        .token_program_id(&token_program);
    if let Some(fa) = freeze_authority {
        b = b.freeze_authority(fa);
    }
    b.send().expect("create mint")
}

pub fn create_token_account(
    svm: &mut LiteSVM,
    payer: &Keypair,
    mint: &Pubkey,
    owner: &Pubkey,
    token_program: Pubkey,
) -> Pubkey {
    if token_program == TOKEN_2022 {
        let account = Keypair::new();
        let lamports = svm.minimum_balance_for_rent_exemption(165);
        let ix1 = solana_system_interface::instruction::create_account(
            &payer.pubkey(),
            &account.pubkey(),
            lamports,
            165,
            &token_program,
        );
        let ix2 = spl_token_2022_interface::instruction::initialize_account(
            &token_program,
            &account.pubkey(),
            mint,
            owner,
        )
        .expect("initialize_account");
        send(svm, &[payer, &account], ix1).expect("create token account");
        send(svm, &[payer], ix2).expect("init 2022 token account");
        return account.pubkey();
    }
    litesvm_token::CreateAccount::new(svm, payer, mint)
        .owner(owner)
        .token_program_id(&token_program)
        .send()
        .expect("create token account")
}

pub fn mint_to(
    svm: &mut LiteSVM,
    payer: &Keypair,
    mint: &Pubkey,
    dest: &Pubkey,
    authority: &Keypair,
    amount: u64,
    token_program: Pubkey,
) {
    if token_program == TOKEN_2022 {
        let ix = spl_token_2022_interface::instruction::mint_to_checked(
            &token_program,
            mint,
            dest,
            &authority.pubkey(),
            &[],
            amount,
            DECIMALS,
        )
        .expect("mint_to");
        send(svm, &[payer, authority], ix).expect("mint_to send");
        return;
    }
    litesvm_token::MintTo::new(svm, payer, mint, dest, amount)
        .owner(authority)
        .token_program_id(&token_program)
        .send()
        .expect("mint_to")
}

#[allow(clippy::too_many_arguments)]
pub fn token_transfer(
    svm: &mut LiteSVM,
    payer: &Keypair,
    mint: &Pubkey,
    source: &Pubkey,
    dest: &Pubkey,
    authority: &Keypair,
    amount: u64,
    token_program: Pubkey,
) {
    if token_program == TOKEN_2022 {
        let ix = spl_token_2022_interface::instruction::transfer_checked(
            &token_program,
            source,
            mint,
            dest,
            &authority.pubkey(),
            &[],
            amount,
            DECIMALS,
        )
        .expect("transfer");
        send(svm, &[payer, authority], ix).expect("transfer send");
        return;
    }
    litesvm_token::Transfer::new(svm, payer, mint, dest, amount)
        .source(source)
        .owner(authority)
        .token_program_id(&token_program)
        .send()
        .expect("transfer")
}

/// Initialize a venue and fund both reserves. Returns
/// (venue, authority, collateral_reserve, usdc_reserve).
#[allow(clippy::too_many_arguments)]
pub fn init_funded_venue(
    svm: &mut LiteSVM,
    payer: &Keypair,
    operator: &Keypair,
    spcx: Pubkey,
    usdc: Pubkey,
    venue_id: u64,
    collateral_reserve_funds: u64,
    usdc_reserve_funds: u64,
) -> (Pubkey, Pubkey, Pubkey, Pubkey) {
    let (venue, _, authority, _, collateral_reserve, _, usdc_reserve, _) = venue_pdas(venue_id);
    let op = operator.pubkey();
    send(
        svm,
        &[payer, operator],
        init_venue_ix(
            &op,
            &payer.pubkey(),
            &venue,
            &authority,
            &collateral_reserve,
            &usdc_reserve,
            &spcx,
            &usdc,
            venue_id,
        ),
    )
    .expect("init_venue");
    if collateral_reserve_funds > 0 {
        let src = create_token_account(svm, payer, &spcx, &op, TOKEN_2022);
        mint_to(
            svm,
            payer,
            &spcx,
            &src,
            operator,
            collateral_reserve_funds,
            TOKEN_2022,
        );
        // Operator funds the reserve with an ordinary token operation.
        token_transfer(
            svm,
            payer,
            &spcx,
            &src,
            &collateral_reserve,
            operator,
            collateral_reserve_funds,
            TOKEN_2022,
        );
    }
    if usdc_reserve_funds > 0 {
        let src = create_token_account(svm, payer, &usdc, &op, CLASSIC_TOKEN);
        mint_to(
            svm,
            payer,
            &usdc,
            &src,
            operator,
            usdc_reserve_funds,
            CLASSIC_TOKEN,
        );
        token_transfer(
            svm,
            payer,
            &usdc,
            &src,
            &usdc_reserve,
            operator,
            usdc_reserve_funds,
            CLASSIC_TOKEN,
        );
    }
    (venue, authority, collateral_reserve, usdc_reserve)
}
