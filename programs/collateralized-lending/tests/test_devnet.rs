#[path = "devnet/chain.rs"]
mod chain;
mod common;
#[path = "devnet/profile.rs"]
mod profile;
#[path = "devnet/scenarios.rs"]
mod scenarios;

use chain::Chain;
use common::market::{artifact, LENDING_ID};
use litesvm::LiteSVM;
use profile::Profile;
use scenarios::Position;
use serde_json::json;
use solana_keypair::{read_keypair_file, Keypair};
use solana_signer::Signer;
use std::{env, fs, path::PathBuf, process::Command};

#[test]
fn req_22_req_46_devnet_generates_isolated_profile_keys() {
    let name = format!("traceability-test-{}", std::process::id());
    let output = Command::new("bash")
        .args(["scripts/devnet.sh", "keys", &name])
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .output()
        .unwrap();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = root.join("tmp/devnet").join(&name);
    assert!(
        output.status.success(),
        "the controlled profile must generate its local identities: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let keys = [
        "operator",
        "borrower",
        "lender",
        "lending-program",
        "swap-program",
        "mock-spcx",
        "mock-usdc",
    ]
    .map(|role| {
        read_keypair_file(dir.join(format!("{role}.json")))
            .unwrap()
            .pubkey()
    });
    assert_eq!(
        keys.into_iter()
            .collect::<std::collections::HashSet<_>>()
            .len(),
        keys.len()
    );
    let again = Command::new("bash")
        .args(["scripts/devnet.sh", "keys", &name])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(again.status.success());
    assert_eq!(again.stdout, output.stdout);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_18_req_25_req_26_req_27_req_30_req_42_req_52_local_profile() {
    let path = env::var("BOOTSTRAP_KEYPAIR_PATH")
        .expect("set the bootstrap keypair for the local SBF build");
    let operator = read_keypair_file(path).unwrap();
    let mut svm = LiteSVM::new();
    let bytes = |program| match env::var_os("DEVNET_PROFILE") {
        Some(dir) => fs::read(PathBuf::from(dir).join(format!("sbf/{program}.so"))).unwrap(),
        None => artifact(program),
    };
    if env::var_os("DEVNET_PROFILE").is_some() {
        for program in ["test_swap", "collateralized_lending"] {
            let elf = bytes(program);
            assert_eq!(&elf[..4], b"\x7fELF", "{program} must be an ELF");
            let flags = u32::from_le_bytes(elf[48..52].try_into().unwrap());
            assert_eq!(
                flags, 3,
                "{program} must use sBPF v3 for deployment on devnet"
            );
        }
    }
    svm.add_program(LENDING_ID, &bytes("collateralized_lending"))
        .expect("load lending SBF v0");
    svm.add_program(test_swap::ID, &bytes("test_swap"))
        .expect("load venue SBF v0");
    svm.airdrop(&operator.pubkey(), 1_000_000_000).unwrap();
    let mut chain = Chain::Local(Box::new(svm));
    let local_key = |role| match env::var_os("DEVNET_PROFILE") {
        Some(dir) => read_keypair_file(PathBuf::from(dir).join(format!("{role}.json"))).unwrap(),
        None => Keypair::new(),
    };
    let profile = Profile::new(
        operator,
        local_key("borrower"),
        local_key("lender"),
        local_key("mock-spcx"),
        local_key("mock-usdc"),
    );
    profile.setup(&mut chain);
    let (terms, limit) = profile::quote(
        &chain,
        LENDING_ID,
        profile.ids.market,
        100_000_000,
        100_000_000,
        100,
        60,
    )
    .unwrap();
    assert_eq!(terms.repayment_total, 101_500_000);
    assert_eq!(limit, 5_625_000_000);
    let now = chain.now();
    chain.advance_to(now + 300);
    assert!(profile::quote(
        &chain,
        LENDING_ID,
        profile.ids.market,
        100_000_000,
        100_000_000,
        100,
        60
    )
    .is_ok());
    chain.advance_to(now + 301);
    assert!(profile::quote(
        &chain,
        LENDING_ID,
        profile.ids.market,
        100_000_000,
        100_000_000,
        100,
        60
    )
    .is_err());
    profile.setup(&mut chain);
    {
        use common::loans::{loan_pdas, request_pda};
        let (request, _) = request_pda(profile.ids.market, 0);
        let (loan, _, _, _, collateral, _, usdc, _, receipt, _) = loan_pdas(request);
        let operator = profile.operator.pubkey();
        let instructions = [loan, collateral, usdc, receipt].map(|address| {
            solana_system_interface::instruction::transfer(&operator, &address, chain.rent(0))
        });
        chain.send(
            "prefund empty derived accounts",
            &[&profile.operator],
            &instructions,
        );
    }
    Position::originate(&profile, &mut chain, true).repay(&mut chain);
    Position::originate(&profile, &mut chain, true).liquidate(&mut chain);
    let funded = Position::originate(&profile, &mut chain, false);
    chain.advance_to(funded.state(&chain).draw_deadline.unwrap());
    funded.refund(&mut chain);
    funded.refund(&mut chain);
}

#[test]
#[ignore = "requires an explicitly selected and funded public devnet profile"]
fn req_18_req_22_req_25_req_26_req_30_req_42_live_devnet_profile() {
    let action = env::var("DEVNET_ACTION").unwrap();
    let dir = PathBuf::from(env::var("DEVNET_PROFILE").unwrap());
    if action == "quote" {
        let manifest: serde_json::Value = serde_json::from_slice(
            &fs::read(dir.join("manifest.json")).expect("deploy profile first"),
        )
        .unwrap();
        let genesis = chain::GENESIS;
        let url = env::var("DEVNET_RPC_URL").unwrap();
        assert_eq!(Chain::rpc(&url, "getGenesisHash", json!([])), genesis);
        assert_eq!(manifest["genesis_hash"], genesis);
        let args = env::var("DEVNET_QUOTE_ARGS").unwrap();
        let inputs: Vec<u64> = args
            .split_whitespace()
            .map(|arg| arg.parse().expect("quote inputs must be unsigned integers"))
            .collect();
        let [collateral, principal, rate, duration] = inputs.as_slice() else {
            panic!("expected collateral, principal, term rate and duration");
        };
        let (terms, limit) = profile::quote(
            &Chain::Devnet(url),
            manifest["programs"]["lending"]
                .as_str()
                .unwrap()
                .parse()
                .unwrap(),
            manifest["market"]["address"]
                .as_str()
                .unwrap()
                .parse()
                .unwrap(),
            *collateral,
            *principal,
            (*rate).try_into().expect("term rate exceeds u16"),
            *duration,
        )
        .expect("quote rejected");
        println!("{terms:#?}\neligible_principal_base_units: {limit}");
        return;
    }
    let key = |role| read_keypair_file(dir.join(format!("{role}.json"))).unwrap();
    let profile = Profile::new(
        key("operator"),
        key("borrower"),
        key("lender"),
        key("mock-spcx"),
        key("mock-usdc"),
    );
    assert_eq!(
        profile.operator.pubkey(),
        collateralized_lending::BOOTSTRAP_AUTHORITY
    );
    assert_eq!(key("lending-program").pubkey(), LENDING_ID);
    assert_eq!(key("swap-program").pubkey(), test_swap::ID);
    let url = env::var("DEVNET_RPC_URL").unwrap();
    assert_eq!(
        Chain::rpc(&url, "getGenesisHash", json!([])),
        chain::GENESIS
    );
    let runtime = Chain::rpc(&url, "getVersion", json!([]));
    let manifest = dir.join("manifest.json");
    let expected_manifest = profile.manifest(&runtime);
    if action != "manifest" || manifest.exists() {
        let mut recorded: serde_json::Value =
            serde_json::from_slice(&fs::read(&manifest).expect("deploy profile first")).unwrap();
        recorded["rpc_runtime"] = runtime;
        assert_eq!(
            recorded, expected_manifest,
            "manifest and current profile differ"
        );
    }
    if action == "manifest" {
        let temporary = manifest.with_extension("tmp");
        fs::write(
            &temporary,
            serde_json::to_string_pretty(&expected_manifest).unwrap(),
        )
        .unwrap();
        fs::rename(temporary, &manifest).unwrap();
        println!("deployment manifest written to {}", manifest.display());
        return;
    }
    let mut chain = Chain::Devnet(url);
    for address in [LENDING_ID, test_swap::ID] {
        assert!(
            chain
                .account(address)
                .is_some_and(|account| account.executable),
            "missing executable at {address}"
        );
    }
    let pending = dir.join("pending-refund.txt");
    if action == "deploy" {
        profile.setup(&mut chain);
        println!("deployment and mock inventory verified");
        return;
    }

    match action.as_str() {
        "run" => {
            assert!(
                !pending.exists(),
                "finish the recorded pending refund first"
            );
            profile.setup(&mut chain);
            Position::originate(&profile, &mut chain, true).repay(&mut chain);
            println!("repay, lender claim and cleanup passed");
            Position::originate(&profile, &mut chain, true).liquidate(&mut chain);
            println!("default, sale, independent claims, sweep and cleanup passed");
            let funded = Position::new(&profile, profile.market(&chain).request_seq);
            let temporary = pending.with_extension("tmp");
            fs::write(&temporary, format!("{}\n", funded.id)).unwrap();
            fs::rename(temporary, &pending).unwrap();
            funded.fund(&mut chain);
            let deadline = funded.state(&chain).draw_deadline.unwrap();
            println!(
                "refund pending: request={} eligible at chain Unix time {deadline}",
                funded.id
            );
        }
        "refund" => {
            let id = fs::read_to_string(&pending)
                .expect("run the scenarios first")
                .trim()
                .parse()
                .unwrap();
            let position = Position::new(&profile, id);
            position.refund(&mut chain);
            fs::remove_file(pending).unwrap();
            println!("refund and cleanup passed for request {id}");
        }
        _ => panic!("unknown devnet action {action}"),
    }
}
