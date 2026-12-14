# Collateralized Lending (devnet test version)

[![CI](https://github.com/kevgathuku/collateralized-lending/actions/workflows/ci.yml/badge.svg)](https://github.com/kevgathuku/collateralized-lending/actions/workflows/ci.yml)

A fixed-term, individually funded collateralized lending protocol on Solana.
Borrowers escrow mock SPCX collateral, individual lenders fund loans, and the
borrower draws down, repays, or — on default — the lender liquidates through
an executable deterministic test venue. There is no lending pool, no partial
repayment, no pre-maturity liquidation, and no protocol absorption of losses.

1. Bootstraps the market and oracle once, pinning identities, venue, and limits (`init_market`)
2. Updates fee, LTV, buffer, and pause atomically, admin-only (`set_market_params`)
3. Flips the pause flag, idempotent (`set_paused`)
4. Opens an immutable loan request with the market counter's ID (`create_request`)
5. Recomputes terms, escrows the exact collateral, records the loan (`accept_and_deposit`)
6. Publishes a chain-timestamped price observation, publisher-only (`refresh_oracle`)
7. Cancels a draft, or returns collateral and cancels an accepted loan (`close_request`)
8. Rechecks LTV, moves lender principal into the vault, issues one receipt (`fund_loan`)
9. Pays the exact principal to the borrower, stamps maturity, activates (`draw_down`)
10. Initializes the mock venue with separate reserves and a price (`init_venue`)
11. Updates the venue price, operator-only (`set_price`)
12. Swaps exact collateral in for floor-priced USDC out via real token CPIs (`swap`)
13. Refunds expired undrawn principal and collateral to fixed recipients (`refund_expired`)
14. Collects the fixed debt and returns the recorded collateral (`repay`)
15. Lets the original lender claim repayment without the receipt (`claim_repay`)
16. Lets the original lender claim liquidation proceeds (`claim_proceeds`)
17. Lets the borrower claim liquidation surplus (`claim_surplus`)
18. Marks an overdue Active loan Defaulted; permissionless, nothing moves (`mark_default`)
19. Sells the recorded collateral through the venue with a lender minimum (`settle_default`)
20. Sweeps donations and closes resolved protocol accounts (`close_resolved`)

Each loan owns isolated vaults; there are no shared pools. The market owns its
oracle; each request maps to exactly one loan. Mock SPCX (Token-2022) is
collateral, mock USDC (classic SPL) is debt and settlement, and each funded
loan gets one zero-decimal informational receipt mint with revoked authority.
The venue holds its own separate reserves and never touches loan vaults except
through the lending program's exact-quantity swap CPI at liquidation.

Authoritative rules live in [`spec/Program_Specification.md`](spec/Program_Specification.md).
Domain language lives in [`GLOSSARY.md`](GLOSSARY.md); trade-offs live in
[`docs/adr/`](docs/adr/).

## Architecture

```text
                    ┌──────────────────────────────┐
                    │          Borrower            │──┐
                    └──────────────────────────────┘  │  signs financial actions
                    ┌──────────────────────────────┐  │
                    │       Original lender        │──┘
                    └──────────────────────────────┘
                    ┌──────────────────────────────┐
                    │ Operator (bootstrap/admin/  │── bootstrap, config, oracle
                    │ publisher/mock issuer/      │   publishes, venue inventory
                    │ venue operator/treasury)    │
                    └──────────────────────────────┘
                    ┌──────────────────────────────┐
                    │            Anyone            │── mark default, close
                    └──────────────────────────────┘   resolved records

  ┌─────────────────────────────┐        ┌──────────────────────────────┐
  │   collateralized_lending    │ CPI    │          test_swap           │
  │                             │ swap   │                              │
  │ Market ── owns ──► TestOracle│        │ TestVenue ── owns ──► price  │
  │   │                         │────────│   │             │            │
  │   ├── LoanRequest ──► Loan  │  exact │   ├── collateral reserve    │
  │   │                    │    │   Q    │   └── USDC reserve          │
  │   │                    ├──► │────────│                              │
  │   │              collateral │ output │                              │
  │   │              USDC vaults│        │                              │
  │   └── receipt mint (0 dec)  │        │                              │
  └─────────────────────────────┘        └──────────────────────────────┘
         Token-2022: collateral               Token-2022: collateral side
         Classic SPL: USDC, receipts           Classic SPL:  USDC side
```

| Program | Localnet ID | Role |
| :---- | :---- | :--- |
| `collateralized_lending` | `Dk4rqKtP5ArGcRGHziScEAnoxDwWxYmXMtjV4wusxDNT` | Markets, requests, loans, oracle, receipts |
| `test_swap` | `94vFGPDXD3uMvwjpgobtqUXGU3gVYVuTxEGnVdGPbhh5` | Executable mock venue with real token CPIs |

The [controlled devnet workflow](docs/devnet.md) generates profile-specific program IDs, builds and deploys both programs, and records the public configuration in a deployment manifest.

### PDA map

All numeric seeds are little-endian `u64`; canonical bumps are stored and
re-verified, never accepted from callers.

| Account | Seeds | Lifetime |
| :---- | :---- | :--- |
| Market | `[b"market", market_id]` | Bootstrap; never closed |
| TestOracle | `[b"oracle", market]` | Market lifetime |
| LoanRequest | `[b"request", market, request_id]` | Monotonic `request_seq`; IDs start at 0, never reused |
| Loan | `[b"loan", request]` | Exactly one per accepted request |
| Vault authority | `[b"vault_authority", loan]` | Address-only PDA signer |
| Collateral vault | `[b"collateral_vault", loan]` | Token-2022 + ImmutableOwner, loan authority |
| USDC vault | `[b"usdc_vault", loan]` | Classic SPL, loan authority |
| Receipt mint | `[b"receipt", loan]` | Classic SPL, 0 decimals, authority revoked |
| TestVenue | `[b"venue", venue_id]` | Operator-owned; not loan cleanup |
| Venue authority / reserves | `[b"venue_authority" / b"..._reserve", venue]` | Test-swap owned |

### Loan lifecycle

```text
        create_request              accept_and_deposit
  (none) ─────────────► Open ──────────────────────────► Accepted
                         │  close_request                  │  fund_loan
                         ▼                                 ▼
                      Cancelled                          Funded ─── draw_down ──► Active
                         ▲                                  │  refund_expired      │ repay / mark_default
                         │  close_request                   ▼                      ▼         ▼
                         └─────────────── (Accepted + Q return)              Refunded      Repaid   Defaulted
                                                                                              └─► Liquidated/Settled
```

Terminal records (`Cancelled`/`Refunded`/`Settled`) never reopen; cleanup
(`close_resolved`) only runs after every entitlement, fee and collateral
obligation resolves. Receipts are informational: transfer or burn changes
nothing about entitlement, eligibility or closure. Anyone may mark an Active loan
defaulted after maturity. The original lender can then sell the recorded
collateral through the configured test venue, subject to a fresh oracle floor
and any higher minimum the lender supplies. Settlement uses the actual USDC
received. After claims resolve, anyone can sweep remaining vault balances to the
borrower's ATAs and return protocol account rent to the recorded payers.

### Happy-path token flow (100 SPCX @ 125 USDC, 10% buffer, 50% LTV)

```text
borrower ──Q=100 SPCX──► collateral vault (escrow at accept)
lender   ──P=5,625 USDC─► USDC vault       (fund; receipt ×1 → lender ATA)
borrower ◄──P=5,625 USDC── USDC vault      (drawdown; Active, maturity set)
borrower ──P+interest+fee─► vault+treasury; Q returned (repay; Repaid)
```

Valuation floors every stage: `raw = floor(Q·X/1e6)`,
`buffered = floor(raw·(10000−B)/10000)`,
`ltv_limit = floor(buffered·L/10000)`, `eligible = min(ltv_limit, cap)`.

## Setup

Requirements: Rust 1.98.1 (see `rust-toolchain.toml`), Solana CLI, Anchor CLI, direnv.

The deployment-authorized bootstrap key is baked into the program at SBF build
time from the `BOOTSTRAP_AUTHORITY` environment variable (see
`programs/collateralized-lending/build.rs`). Local builds and tests use an
ephemeral keypair in the gitignored repo-local `tmp/` dir, wired through the
local (gitignored) `.envrc` (`BOOTSTRAP_KEYPAIR_PATH` + `BOOTSTRAP_AUTHORITY`).
Tests assert the keypair matches the baked-in value and fail loudly otherwise;
CI generates its own ephemeral identity per run.

Wallet for the provider (see `Anchor.toml`):

```txt
~/.config/solana/id.json
```

## Commands

```bash
# build both programs (lending integration tests load both artifacts)
anchor build --ignore-keys --arch v0 --tools-version v1.57 --program-name test_swap
anchor build --ignore-keys --arch v0 --tools-version v1.57 --program-name collateralized_lending
# lint, test, and the requirement-traceability gate (mirrors CI)
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
python3 scripts/check-traceability.py
```

## Tests

### init_market

Bootstraps the market and its oracle once: pins admin, issuer, publisher,
treasury, venue, and limits.

Verifies:

- market and oracle initialize with the pinned identities and limits, exactly once.
- Rejects a second bootstrap (`MarketAlreadyInitialized`).
- Rejects a non-bootstrap signer (`Unauthorized`).
- Rejects out-of-profile limits and substituted accounts or profiles atomically, with no state written.

### set_market_params

Admin-only update of fee, LTV, buffer, and pause — all-or-nothing.

Verifies:

- the admin can change only fee, LTV, buffer, and pause; every other field stays pinned.
- Rejects non-admin writes (`Unauthorized`).

### set_paused

Idempotent pause-flag flip, admin-only.

Verifies:

- a paused market rejects new requests (`MarketPaused`).

### create_request

Opens an immutable request with the market counter's ID, then bumps the counter.

Verifies:

- allocates the expected ID and increments the counter.
- Rejects over-cap and out-of-bounds inputs.
- Needs an unpaused market and a fresh oracle feed (`MarketPaused`, `OracleStale`).
- Rejects unpinned or unknown-version oracles.

### accept_and_deposit

Recomputes terms, escrows the exact collateral, and records the loan as Accepted.

Verifies:

- escrows exactly Q and records the recomputed TermsV1.
- Rejects tampered or stale expected-terms atomically, vaults untouched (`TermsMismatch`).
- Rejects wrong-borrower accepts and accepts on non-Open requests.
- Rejects changed mint profiles and unsupported account extensions (`InvalidCollateralProfile`).

### refresh_oracle

Publisher posts a chain-timestamped observation; bad input keeps the prior one.

Verifies:

- publisher-only update stamped with chain time.
- Rejects substituted market or oracle accounts.
- Rejects zero, over-max, and over-1%-confidence observations atomically, keeping the prior observation.

### close_request

Cancels a draft, or returns escrowed collateral and cancels an accepted-but-unfunded loan.

Verifies:

- draft closes with nothing moved; accepted close returns exactly Q.
- Rejects wrong-borrower closes and closes on funded loans (`InvalidState`).

### fund_loan

Rechecks LTV against the live market, moves principal into the vault, issues one receipt, revokes the mint.

Verifies:

- moves exactly P, mints exactly one receipt to the lender, revokes mint authority.
- rechecks current LTV without repricing the loan (`LtvExceeded`).
- Rejects expired, replayed, or mismatched-terms funding (`RequestExpired`, `TermsMismatch`).

### draw_down

Pays the exact principal to the borrower, stamps maturity from draw time, activates the loan.

Verifies:

- pays exactly P and sets maturity from the draw timestamp.
- Rejects wrong-state, wrong-terms, and past-deadline drawdowns (`DrawdownExpired`, `InvalidState`).
- Skips the LTV gate but still requires a fresh oracle and secured custody (`OracleStale`, `CollateralNotSecured`).

### refund_expired

Refunds expired undrawn principal and collateral to fixed recipient ATAs; either party can trigger it.

Verifies:

- returns exactly P to the lender and Q to the borrower at the deadline, callable by either party; ATA rent is charged to the actor.
- lands in `Refunded` with lender, surplus, fee, and collateral all resolved.
- Rejects a repeat refund (`InvalidState`).

### repay

Collects the fixed stored debt and returns the recorded collateral, maturing inclusively.

Verifies:

- only the borrower can repay; a lender attempt fails (`Unauthorized`).
- demands the exact debt down to the unit; one unit short fails with insufficient funds.
- repays at or before maturity, rejects after it (`RepaymentExpired`).
- records the lender entitlement and fee without resolving them; repeat repays fail (`InvalidState`).
- borrower-as-treasury still records the fee paid.
- a frozen collateral vault fails the transfer without partial effects.

### claim_repay

Lets the original lender claim an exactly-repaid loan; the receipt is informational only.

Verifies:

- only the original lender claims, even after the receipt is burned (`Unauthorized`).
- pays exactly the recorded entitlement and settles the loan.
- Rejects repeat claims (`InvalidState`).

### claim_proceeds

Lets the original lender claim liquidation proceeds from a liquidated loan.

Verifies:

- only the original lender claims proceeds (`Unauthorized`).
- works in either claim order with no expiry; first claim keeps `Liquidated`, second settles.
- Rejects replays (`AlreadyClaimed`) and post-settlement claims (`InvalidState`).

### claim_surplus

Lets the borrower claim leftover liquidation surplus from a liquidated loan.

Verifies:

- only the borrower claims surplus (`Unauthorized`).
- pays the exact surplus alongside the lender's proceeds, in either order.
- each claim entry point works independently of the others.

### mark_default

Marks an overdue Active loan Defaulted. Permissionless: anyone may call it, no tokens move, and no oracle is read.

Verifies:

- marks Active → Defaulted strictly after maturity; at-or-before maturity fails (`LoanNotMatured`).
- moves no tokens and reads no oracle.

### settle_default

Sells the loan's recorded collateral through the configured test venue: real swap CPI, floor-priced by a fresh oracle, bounded below by a lender-supplied minimum. Records the actual USDC received.

Verifies:

- executes a real venue swap and records the actual proceeds for the waterfall.
- rejects bad routes and retries atomic CPI failures without partial state.
- rejects a stale price feed (`OracleStale`) and proceeds below the lender minimum (`InsufficientProceeds`).

### close_resolved

Sweeps donations and closes resolved protocol accounts, returning rent to the recorded payers.

Verifies:

- sweeps gift balances and returns each account's rent.
- closes cancelled drafts and unfunded loans that never opened USDC vaults.

### init_venue

Initializes the venue with separate collateral/USDC reserves and an initial price.

Verifies:

- venue starts with separate reserve PDAs and the requested price.
- Rejects invalid profiles and out-of-bounds prices atomically, with no state written.

### set_price

Operator-only price update within `0..=1_000_000_000_000`.

Verifies:

- only the operator moves the price.
- Rejects out-of-range prices, keeping the prior price.

### swap

Moves exact collateral in and pays floor-priced USDC out through real Token/Token-2022 CPIs.

Verifies:

- output equals `floor(units·price/1e6)` exactly; debits and credits balance.
- Rejects below-minimum output and empty reserves (`OutputBelowMinimum`, `InsufficientReserves`).
- Failed swaps leave every token balance and the price untouched.

### lifecycle

Pure state-machine rules (`LoanLifecycle::resume`), example-tested plus a randomized sequence fuzz.

Verifies:

- request transitions are explicit and terminal; active loans never return to origination or refund.
- funding expires at seven days and cannot repeat; only drawdown activates, with maturity from draw time.
- drawdown and refund deadlines never overlap.
- undrawn and repaid loans cannot default; repayment and default are mutually exclusive.
- terminal loans never reopen; pending claims can still resolve.
- timestamp arithmetic refuses overflow without mutation.
- the sequence fuzz replays random action orders and checks the rules after every step.

### financial

Staged integer valuation math with flooring at every stage, example-tested plus generated-bounds fuzz.

Verifies:

- values record collateral with flooring at each stage (raw → buffered → LTV limit → capped).
- rejects principal above current LTV or market cap without resizing.
- computes whole-term interest, fee, and repayment with flooring; rejects math overflow.
- enforces amount, duration, and rate bounds at the edges; configured bounds bind tighter markets; init limits may only tighten within profile.
- compares every expected TermsV1 field on accept, fund, and draw.

### recovery

Settlement paths for loans originated on-chain through IX-04/05/08/09 on LiteSVM: repayment, lender claims, liquidation, and refund.

Verifies:

- repays exactly, then the original lender claims without the receipt.
- claims liquidation proceeds in either order, without expiry.
- failed collateral CPIs roll back without partial effects.
- refunds at the deadline to fixed recipient ATAs, callable by either party.
- the recovery sequence fuzz checks the rules after every step.

### sequence fuzz

Randomized instruction sequences over market config, origination, recovery, default/close, and venue swaps check every scoped rule after each attempted step — including rejections, which must leave program state and token balances unchanged. Replay a failing seed with `LENDING_FUZZ_SEED=<seed>`.

## Notes

- Tests run against the freshly built `.so` — rebuild after any `src/` change
- Lending tests embed `test_swap.so` at compile time, including during Anchor's lending IDL build; use SBF v0 for the LiteSVM fixtures
- Tests build instructions through shared helpers in `programs/*/tests/common/`
- Token setup (mints, ATAs, funding) goes through real Token/ATA program transactions via builders; vaults use 170-byte immutable-owner accounts
- State-changing test setup goes through real instructions, not direct account writes
- Tests are requirement-named (`test_<domain>.rs`); the traceability gate enforces the naming and Rule fuzz coverage
- Current stack: Anchor 1.2.2, LiteSVM 0.16, Rust 1.98.1
