# Controlled devnet profile

This profile uses six-decimal Mock SPCX under Token-2022 and six-decimal Mock USDC under classic SPL Token. The operator retains both mint authorities. Neither mint has a freeze authority or optional mint extensions. Both mocks have no backing or redemption value. The market uses the operator-controlled test oracle and the pinned test-swap program with separate reserves.

## Build and rehearse

Use Rust 1.98.1, Solana CLI 4.1.2, cargo-build-sbf 4.1.0, and platform-tools v1.57 with SBF Rust 1.95.0. The deployment profile builds sBPF v3 for public devnet. The workspace CI builds sBPF v0 for the existing LiteSVM 0.16.0 fixtures. See the [Solana sBPF v3 rollout](https://solana.com/es/upgrades/sbpfv3-programs). The live runner also uses Bash, curl, and Python 3.

```bash
scripts/devnet.sh keys demo
scripts/devnet.sh build demo
scripts/devnet.sh local-test demo
```

The first command prints public addresses and creates seven keypairs in `tmp/devnet/demo/` under a restrictive umask. Keep this directory private. Reusing the profile name preserves its identities. The operator signs bootstrap, administration, oracle publication, mock issuance, venue configuration, and treasury operations. Borrower and lender use independent wallets. The build compiles the bootstrap and both program IDs into the profile’s binaries. It writes the binaries under the profile’s `sbf/` directory.

## Deploy and run

Airdrop devnet SOL to the printed operator address for the same profile name you pass to the runner. The operator pays program and loader-buffer rent and tops up the borrower and lender to 0.1 SOL for test fees and rent. The program and mock mint keypairs need no airdrop. An existing lender balance can be used as-is. Use one runner per profile. Commands default to `https://api.devnet.solana.com`. Set `DEVNET_RPC_URL` to use another devnet endpoint. Live commands verify genesis `EtWTRABZaYq6iMfeYKouRu166VU2xqa1wcaWoxPkrZBG` before sending transactions.

```bash
scripts/devnet.sh deploy demo
scripts/devnet.sh run demo
# After the logged on-chain refund deadline:
scripts/devnet.sh refund demo
```

- `deploy` builds both programs, writes the public manifest, verifies deployed executable bytes at the generated addresses, initializes the mock mints, venue, market and oracle, and funds reserve inventory and actor accounts. Running it again reuses matching programs and tops up inventory. Use a new profile for a different build or identity.
- `run` repays a loan and claims repayment as the original lender. A second loan defaults after the on-chain maturity, sells through the test venue after an oracle and venue price update, and pays the lender, treasury, and borrower. It donates seven Mock USDC base units to the loan vault to exercise the cleanup sweep. It checks each payout, reserve changes, removal of protocol records and vaults, and return of rent to the recorded payers.
- `run` also funds a third loan without drawing it down and records its request ID and refund deadline. `refund` uses that ID to return the principal to the original lender and collateral to the borrower, then closes the records. The fixed 24-hour drawdown window uses chain time. If called early, the command prints the eligibility timestamp and the pending refund remains available.
- The profile writes public configuration and derived addresses to `manifest.json`, transaction signatures and scenario outcomes to `runtime.log`, and the undrawn request ID to `pending-refund.txt`. A timeout can follow a successful submission. Check the logged signature and loan address before retrying a failed run.

## Preview a quote

The quote reads the deployed market, oracle, and chain clock without signing or sending a transaction. The first two amounts use six-decimal base units, followed by the whole-term rate in basis points and duration in seconds. This example quotes 100 Mock USDC against 100 Mock SPCX at 1% for 60 seconds.

```bash
scripts/devnet.sh quote demo 100000000 100000000 100 60
```

The preview prints the exact terms and eligible principal in base units. The configured publisher must refresh an expired observation before a quote can succeed.

## Runtime verification

| Environment | Result |
| --- | --- |
| LiteSVM with generated profile identities and sBPF v3 | The generated sBPF v3 demo passed setup, repeated setup, repayment and claim, default sale and surplus, sweep, refund and cleanup. The local test advances the LiteSVM clock to reach maturity and the refund deadline. |
| Public devnet, 2026-12-14 | Both sBPF v3 programs deployed on Agave 4.5.0. Repayment, default liquidation, lender and borrower claims, sweep, and cleanup passed. The undrawn refund is funded and eligible at 2026-12-15 15:51:07 UTC. |

See the [devnet demo walkthrough](devnet-demo.md) for confirmed transactions and expected balance changes.

The runtime results apply to the controlled mock profile. Actual SPCX, production price feeds and Jupiter remain outside this milestone. See the [program specification](../spec/Program_Specification.md) for the approved rules and [Solana’s cluster documentation](https://solana.com/developers/docs/references/clusters) for devnet RPC and faucet information.
