use anchor_lang::prelude::Pubkey;
use base64::{engine::general_purpose::STANDARD, Engine};
use litesvm::LiteSVM;
use serde_json::{json, Value};
use solana_account::Account;
use solana_clock::Clock;
use solana_instruction::Instruction;
use solana_keypair::Keypair;
use solana_signer::Signer;
use solana_transaction::Transaction;
use std::{process::Command, thread::sleep, time::Duration};

pub enum Chain {
    Local(Box<LiteSVM>),
    Devnet(String),
}

pub const GENESIS: &str = "EtWTRABZaYq6iMfeYKouRu166VU2xqa1wcaWoxPkrZBG";

impl Chain {
    pub fn rpc(url: &str, method: &str, params: Value) -> Value {
        let body = json!({"jsonrpc":"2.0","id":1,"method":method,"params":params}).to_string();
        let response = Command::new("curl")
            .args([
                "--silent",
                "--show-error",
                "--fail",
                "--max-time",
                "20",
                "--retry",
                "3",
                "--retry-max-time",
                "30",
                "-H",
                "Content-Type: application/json",
                "--data",
                &body,
                "--",
                url,
            ])
            .output()
            .expect("run curl");
        assert!(
            response.status.success(),
            "{method}: {}",
            String::from_utf8_lossy(&response.stderr)
        );
        let value: Value = serde_json::from_slice(&response.stdout).expect("RPC JSON");
        assert!(value["error"].is_null(), "{method}: {}", value["error"]);
        value.get("result").expect("RPC result").clone()
    }

    pub fn account(&self, address: Pubkey) -> Option<Account> {
        match self {
            Self::Local(svm) => svm.get_account(&address),
            Self::Devnet(url) => {
                let info = &Self::rpc(
                    url,
                    "getAccountInfo",
                    json!([
                        address.to_string(), {"encoding":"base64","commitment":"confirmed"}
                    ]),
                )["value"];
                if info.is_null() {
                    return None;
                }
                Some(Account {
                    lamports: info["lamports"].as_u64().unwrap(),
                    data: STANDARD.decode(info["data"][0].as_str().unwrap()).unwrap(),
                    owner: info["owner"].as_str().unwrap().parse().unwrap(),
                    executable: info["executable"].as_bool().unwrap(),
                    rent_epoch: info["rentEpoch"].as_u64().unwrap(),
                })
            }
        }
    }

    pub fn rent(&self, size: usize) -> u64 {
        match self {
            Self::Local(svm) => svm.minimum_balance_for_rent_exemption(size),
            Self::Devnet(url) => Self::rpc(
                url,
                "getMinimumBalanceForRentExemption",
                json!([size, {"commitment":"confirmed"}]),
            )
            .as_u64()
            .unwrap(),
        }
    }

    pub fn now(&self) -> i64 {
        match self {
            Self::Local(svm) => svm.get_sysvar::<Clock>().unix_timestamp,
            Self::Devnet(_) => {
                let clock = self
                    .account(anchor_lang::prelude::pubkey!(
                        "SysvarC1ock11111111111111111111111111111111"
                    ))
                    .unwrap();
                wincode::deserialize::<Clock>(&clock.data)
                    .unwrap()
                    .unix_timestamp
            }
        }
    }

    pub fn advance_to(&mut self, timestamp: i64) {
        if let Self::Local(svm) = self {
            let mut clock = svm.get_sysvar::<Clock>();
            clock.unix_timestamp = clock.unix_timestamp.max(timestamp);
            svm.set_sysvar(&clock);
        } else {
            for _ in 0..90 {
                if self.now() >= timestamp {
                    return;
                }
                sleep(Duration::from_secs(2));
            }
            panic!("chain clock did not reach {timestamp}");
        }
    }

    pub fn send(&mut self, label: &str, signers: &[&Keypair], instructions: &[Instruction]) {
        let payer = signers[0].pubkey();
        match self {
            Self::Local(svm) => {
                svm.expire_blockhash();
                let tx = Transaction::new_signed_with_payer(
                    instructions,
                    Some(&payer),
                    signers,
                    svm.latest_blockhash(),
                );
                svm.send_transaction(tx)
                    .unwrap_or_else(|error| panic!("{label}: {error:?}"));
            }
            Self::Devnet(url) => {
                let recent = Self::rpc(
                    url,
                    "getLatestBlockhash",
                    json!([{"commitment":"confirmed"}]),
                );
                let blockhash = recent["value"]["blockhash"]
                    .as_str()
                    .unwrap()
                    .parse()
                    .unwrap();
                let tx = Transaction::new_signed_with_payer(
                    instructions,
                    Some(&payer),
                    signers,
                    blockhash,
                );
                let signature = tx.signatures[0].to_string();
                println!("{label}: {signature}");
                let wire = STANDARD.encode(wincode::serialize(&tx).unwrap());
                let sent = Self::rpc(
                    url,
                    "sendTransaction",
                    json!([
                        wire, {"encoding":"base64","preflightCommitment":"confirmed"}
                    ]),
                );
                assert_eq!(sent, signature);
                for _ in 0..45 {
                    let result = Self::rpc(url, "getSignatureStatuses", json!([[signature]]));
                    let status = &result["value"][0];
                    assert!(status["err"].is_null(), "{label} {signature}: {status}");
                    if matches!(
                        status["confirmationStatus"].as_str(),
                        Some("confirmed" | "finalized")
                    ) {
                        return;
                    }
                    sleep(Duration::from_secs(2));
                }
                panic!("{label}: confirmation timed out for {signature}");
            }
        }
    }
}
