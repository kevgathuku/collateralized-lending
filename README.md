# Collateralized Lending (devnet test version)

A fixed-term, individually funded collateralized lending protocol on Solana.
Borrowers escrow mock SPCX collateral, individual lenders fund loans, and the
borrower draws down, repays, or — on default — the lender liquidates through
an executable deterministic test venue. There is no lending pool, no partial
repayment, no pre-maturity liquidation, and no protocol absorption of losses.

Authoritative rules live in [`spec/Program_Specification.md`](spec/Program_Specification.md).
Domain language lives in [`GLOSSARY.md`](GLOSSARY.md); trade-offs live in
[`docs/adr/`](docs/adr/).

## Programs

| Program | Localnet ID | Role |
| :---- | :---- | :--- |
| `collateralized_lending` | `Dk4rqKtP5ArGcRGHziScEAnoxDwWxYmXMtjV4wusxDNT` | Markets, requests, loans, oracle, receipts |
| `test_swap` | `94vFGPDXD3uMvwjpgobtqUXGU3gVYVuTxEGnVdGPbhh5` | Executable mock venue with real token CPIs |

No devnet program IDs exist yet: `Anchor.toml` declares `[programs.localnet]`
only. Concrete devnet key generation plus the deployment manifest is tracked
work (see [Bootstrap](#bootstrap--deployment-identities) and bead `zpe`).

Mock assets (devnet profile): six-decimal Mock SPCX under Token-2022 for
collateral; six-decimal Mock USDC under classic SPL for debt and settlement;
one zero-decimal informational receipt mint per funded loan.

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

Each loan owns isolated vaults; there are no shared pools. The venue holds
its own separate reserves and never touches loan vaults except through the
lending program's exact-quantity swap CPI at liquidation.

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
nothing about entitlement, eligibility or closure.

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

## Instructions

| ID | Handler | Signer | Effect |
| :---- | :---- | :---- | :--- |
| IX-01 | `init_market` | Deployment bootstrap | Market + TestOracle once; pins identities, venue, limits |
| IX-02 | `set_market_params` | Admin | Fee/LTV/buffer/pause only; atomic |
| IX-03 | `set_paused` | Admin | Pause flag only; idempotent |
| IX-04 | `create_request` | Borrower | Open immutable request; counter +1 checked |
| IX-05 | `accept_and_deposit` | Borrower | Recompute/compare TermsV1; escrow Q; Loan Accepted |
| IX-06 | `refresh_oracle` | Publisher | Chain-timestamped observation; bad input keeps prior |
| IX-07 | `close_request` | Borrower | Cancel draft, or return Q and cancel accepted loan |
| IX-08 | `fund_loan` | Lender | Recheck LTV/profile; transfer P; receipt ×1, authority revoked; Funded |
| IX-09 | `draw_down` | Borrower | Fresh oracle + custody, no LTV gate; transfer P; Active + maturity |
| VX-01 | `init_venue` | Operator | Venue, authority, both reserve PDAs; pinned mock profile |
| VX-02 | `set_price` | Operator | Price only; `0..=1e12` |
| VX-03 | `swap` | Source authority | Exact collateral in, floor-priced USDC out; atomic |

Every financial instruction asserts exact debit/credit postconditions and
leaves program state and token balances unchanged on rejection. Oracle health
(age ≤ 300s, 1 ≤ price ≤ max, confidence ≤ 100 bps) gates quotes, acceptance,
funding, drawdown and sale — never repayment, claims, cleanup or default
marking.

## Bootstrap & deployment identities

**Resolved:** no deployment identity is hardcoded or auto-generated.

- The deployment-authorized bootstrap key is baked into the program at SBF
  build time from the `BOOTSTRAP_AUTHORITY` environment variable (see
  `programs/collateralized-lending/build.rs`). It is never passed as an
  instruction argument, and the initial admin/publisher/issuer/operator/
  treasury roles all start as that signer (single-operator test profile).
- Local builds/tests use an ephemeral keypair in the gitignored repo-local
  `tmp/` dir, wired through the local (gitignored) `.envrc`:
  `BOOTSTRAP_KEYPAIR_PATH` + `BOOTSTRAP_AUTHORITY`. Tests assert the keypair
  matches the baked-in value and fail loudly otherwise. CI generates its own
  ephemeral identity per run.
- Concrete devnet keypairs, `[programs.devnet]`, and the deployment manifest
  (cluster identity, program IDs, role keys, mock mints, market addresses)
  are still to be created at deployment time — tracked, not forgotten.

## Development

```sh
# one-time: allow direnv to load .envrc (sets BOOTSTRAP_* from tmp/)
direnv allow
# every gate, in order (mirrors CI):
cargo fmt --all -- --check
anchor build --ignore-keys --arch v0 --program-name test_swap
anchor build --ignore-keys --arch v0 --program-name collateralized_lending
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
python3 scripts/check-traceability.py
```

Tests are requirement-named (`test_<domain>.rs`) plus seeded Rule
sequence-fuzz suites (`*_fuzz.rs`); replay a failing seed with
`LENDING_FUZZ_SEED=<seed>`. Build the test swap first because lending's tests
embed `test_swap.so` at compile time, including during Anchor's lending IDL
build. Use SBF v0 for the LiteSVM fixtures. Current stack: Anchor 1.2.2,
LiteSVM 0.16, Rust 1.98.1.
