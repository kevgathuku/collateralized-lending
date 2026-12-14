# Program Specification: RWA Collateralized Lending Protocol

## Purpose and milestone

A fixed-term, individually funded collateralized lending protocol on Solana. This specification defines the confirmed **devnet testing version**. Mock SPCX and Mock USDC have no underlying-asset backing or redemption promise. The test oracle and executable test swap venue make normal paths, defaults and failures reproducible. Closing a design issue means its decisions are resolved, not that its requirements are implemented or tested.

In scope: one collateral/debt pair per market; borrower-proposed whole-term interest; exact accepted terms; collateral escrow before individual lender funding; separate drawdown; full repayment; default sale for the same debt asset; original-lender claims, borrower surplus and terminal cleanup. No common lending pool, pre-maturity price liquidation, direct lender collateral seizure, partial repayment, receipt trading feature, claim expiry, administrative withdrawal bypass or protocol absorption of lender loss.

Actual SPCX mainnet reference: `SPCXxcqXj6e5dJDVNovHN8744zkbhM2bYudU45BimGb`, Token-2022, six decimals. Actual SPCX extensions/issuer controls, production oracle integration and Jupiter are outside this milestone. They require a separate reviewed integration profile; success with mock tokens proves none of them.

## Assets, identities and deployment profile

| Role | Devnet asset / behavior | Owning token program |
| :---- | :---- | :---- |
| Collateral | Clearly labeled Mock SPCX; six decimals; no optional mint extensions; mint authority is designated test operator; no freeze authority | Canonical Token-2022 |
| Debt and settlement | Clearly labeled Mock USDC; six decimals; operator mint authority; no freeze authority | Canonical classic SPL Token |
| Receipt | One zero-decimal token per funded loan; distinct mint; mint authority revoked immediately after issuance; transferable/burnable but never financial authorization | Canonical classic SPL Token |

Canonical Token-2022 program: `TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb`. Canonical classic SPL Token program: `TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA`. Validate executable System and Associated Token Program identities against their canonical SDK constants. Validate account program owner separately from token-account authority.

One designated operator initially serves bootstrap, admin, publisher, mock issuer, venue operator and treasury roles. Each role is still explicitly checked against its stored identity. The deployment-authorized bootstrap key is enforced on-chain from the build/deployment profile, never supplied as an unauthenticated instruction argument. The initial admin is that signer. No reinitialization, role rotation, integration substitution or market closure exists in this version. Replace identities through a new market/deployment profile.

Pin compatible build/runtime versions and SBF architecture for both devnet and LiteSVM fixtures; verify artifact loading explicitly in instruction-integration tests rather than ignoring an incompatible program-load failure. The deployment manifest records cluster/genesis identity, lending and test-swap program IDs, bootstrap/operator/treasury public keys, both mock mints and programs, market version/derived addresses, and initial configuration. Generate or select concrete addresses before deployment; store private keys outside tracked source. Compile the authorized bootstrap and test-swap identities into the deployment profile and verify the on-chain program IDs against the manifest. Concrete key generation is deployment work, not an unresolved economic policy. No real-value tokens are used.

## Actors and use cases

Borrower and original lender sign their financial actions. The operator initializes/configures test infrastructure, publishes test observations and supplies venue inventory. Anyone may mark eligible default or perform terminal cleanup. Receipt holders other than the original lender have no financial rights. Real-world issuers and market venues are future integration stakeholders, not dependencies of this test profile.

| ID | Name | Signer / responsibility | Result |
| :---- | :---- | :---- | :---- |
| UC-01 | Request loan | Borrower | Open request containing collateral, principal, term rate and duration |
| UC-02 | Review quote | Borrower, off-chain preview | Exact TermsV1 and eligible-principal limit |
| UC-03 | Accept and deposit | Borrower | Confirm exact terms, escrow recorded collateral, create Accepted loan |
| UC-04 | Cancel unfunded request/loan | Borrower | Cancel draft or unfunded accepted offer; return recorded collateral if held |
| UC-05 | Fund loan | Lender | Transfer principal; record original lender; issue informational receipt |
| UC-06 | Draw down | Borrower | Receive principal, start duration and enter Active |
| UC-07 | Repay | Borrower | Pay full stored debt through maturity, release collateral, enter Repaid |
| UC-08 | Claim repayment | Original lender | Consume positive recorded entitlement once; no receipt needed |
| UC-09 | Default and liquidate | Anyone marks default; original lender executes sale | Defaulted then actual-token sale, allocation, loss recording and Liquidated/Settled |
| UC-10 | Claim recovery | Original lender | Claim positive recovery independently of borrower surplus |
| UC-11 | Configure protocol | Authorized bootstrap/admin | Initialize pinned profile; update permitted parameters only |
| UC-12 | Assess collateral | Lending program using TestOracle | Integer valuation and current borrowing eligibility |
| UC-13 | Publish price | Pinned publisher | Authenticated on-chain observation with chain-assigned publication time |
| UC-14 | Refund undrawn | Borrower or original lender, independently | Return principal and collateral after drawdown deadline; no interest/fee |
| UC-15 | Claim surplus | Borrower | Consume recorded liquidation surplus once, with no expiry |
| UC-16 | Sweep and close | Anyone | Resolve terminal excess assets to borrower ATAs; refund protocol-account rent |
| UC-17 | Configure/fund test venue | Pinned venue operator; inventory funded with ordinary token operations | Executable deterministic venue with separate reserves |

## Configuration and exact financial rules

All quantities are unsigned token base units; all deadlines use `Clock.unix_timestamp` seconds. Both financial assets use six decimals. Use checked `u128` intermediates for products/sums, floor integer division at every stated stage, and checked conversion to `u64`; reject overflow/underflow with no changes. Never use floats. Confidence comparisons also use checked integers.

| Setting | Initial devnet value | Mutability within market |
| :---- | :---- | :---- |
| Minimum/maximum duration | 60 / 604,800 seconds, inclusive | Fixed at initialization |
| Minimum/maximum principal | 1,000,000 / 10,000,000,000 base units (1 / 10,000 Mock USDC) | Fixed |
| Maximum collateral | 1,000,000,000,000 base units (1,000,000 Mock SPCX) | Fixed |
| Maximum term rate | 10,000 bps; zero rate permitted | Fixed |
| Maximum protocol fee | 1,000 bps | Fixed |
| Current protocol fee | 50 bps | Admin mutable within configured maximum |
| Current maximum LTV | 5,000 bps | Admin mutable, 0..10,000 inclusive |
| Current volatility buffer | 1,000 bps | Admin mutable, 0..10,000 inclusive |
| Funding window | 604,800 seconds from acceptance | Fixed |
| Drawdown window | 86,400 seconds from funding | Fixed |
| Maximum oracle age | 300 seconds inclusive | Fixed |
| Maximum confidence / price | 100 bps inclusive | Fixed |
| Maximum oracle/venue price | 1,000,000,000,000 quote units (1,000,000 Mock USDC per whole Mock SPCX) | Fixed |
| Minimum liquidation ratio | 9,500 bps of current unbuffered oracle value | Fixed |
| Oracle/venue initial price | 125,000,000 quote units; initial confidence 0 | Authorized price updates only |
| Pause | false initially | Admin mutable |

Initialization validates ordered positive amount/duration limits representable in their fields, min <= max, positive collateral cap, bps bounds, current fee <= max fee, both mint decimals = 6, fixed program/authority/profile identities and coherent derived accounts. Configurable initialization limits may tighten the listed maxima, not exceed this devnet profile; minimum duration/principal cannot be below the listed minima. Fixed windows/health/price bounds and liquidation ratio use the listed values. This provides one bounded profile while allowing smaller test markets. Existing accepted terms are never recomputed after fee changes; funding eligibility alone uses current LTV/buffer.

Let `Q` be recorded collateral base units, `P` principal base units, `X` price quote units per whole collateral token, `B` buffer bps, `L` maximum LTV bps, `R` borrower term rate and `F` current fee bps:

```text
raw_value      = floor(Q * X / 1_000_000)
buffered_value = floor(raw_value * (10_000 - B) / 10_000)
ltv_limit      = floor(buffered_value * L / 10_000)
eligible_limit = min(ltv_limit, market.max_principal)
interest       = floor(P * R / 10_000)
fee            = floor(P * F / 10_000)
repayment      = P + interest + fee
venue_output   = floor(Q * venue.price_units / 1_000_000)
sale_floor     = floor(raw_value * 9_500 / 10_000)
effective_min  = max(caller_minimum, sale_floor)
```

Require positive Q and principal, principal >= minimum, Q <= collateral cap, duration/rate within bounds, and P <= eligible_limit. Never silently resize. Executable liquidity depth is excluded: individual lender funding and venue inventory are separate checks. Valuation uses requested/recorded Q, never a vault's donated surplus. For 100 Mock SPCX at 125 Mock USDC, a 10% buffer and 50% LTV permit 5,625 Mock USDC. At principal 100 Mock USDC, 100 bps term interest and 50 bps fee, repayment is exactly 101.5 Mock USDC, regardless of early repayment time.

`TermsV1` is the canonical ordered fixed-size tuple below. The borrower submits all expected fields to acceptance; the program recomputes from the immutable request and current valid price/configuration, compares exactly, then transfers collateral and stores it. A mismatch rejects and requires a new confirmation. There is no stored quote account, signed off-chain quote dependency, independent quote expiry or later amendment. Lenders fund only against an exact expected stored TermsV1. Funding rechecks current valuation/LTV/buffer but never recalculates stored interest/fee. Drawdown checks fresh oracle and secured recorded collateral/profile without another LTV gate or repricing.

## Requirements

| ID | Requirement | Traces to | Test |
| :---- | :---- | :---- | :---- |
| REQ-13 Behaviour | Value only the recorded collateral quantity using the valid test feed, then apply the volatility buffer; floor each stage. Liquidity-depth underwriting is excluded. | UC-01, UC-02, UC-03, UC-12 | 100 Mock SPCX at 125 Mock USDC with 10% buffer has buffered value 11,250 Mock USDC. Donations do not increase that value. |
| REQ-14 Behaviour | At acceptance and funding, principal must not exceed the current buffered-value/LTV limit or configured principal cap; reject rather than resize. | UC-01, UC-02, UC-03, UC-05, UC-12 | Buffered value 11,250 with 50% LTV permits at most 5,625. One base unit above the cap fails without transfers. Funded drawdown does not recheck LTV. |
| REQ-15 Access | The program shall only allow the original borrower to cancel and redeem the collateral for an unfunded loan | UC-04 | Given Borrower A with a deposited collateral of 100 SPCX, when Borrower B tries to redeem the collateral, the request is refused and no collateral moves |
| REQ-16 Refusal | The program shall only allow drawing down on loans with the collateral secured | UC-06 | Given no collateral is deposited, the program shall not allow drawing down  |
| REQ-17 Behaviour | Funding atomically records the original lender, transfers principal and issues exactly one informational receipt in a distinct classic SPL mint with zero decimals; revoke further mint authority in the same transaction. | UC-05 | Receipt supply is one at issuance, mint authority is None afterward; failed transfer/mint/revocation leaves the loan unfunded. Later transfer/burn does not alter entitlement; burned receipts are not reissued. |
| REQ-18 Behaviour | Repayment collects the full stored principal, whole-term interest and fee, pays the stored fee to treasury, releases recorded collateral and enters Repaid atomically. | UC-07 | Below-due funds cannot release collateral; exact due succeeds; early repayment owes full agreed interest/fee. No excess debit or partial repayment. |
| REQ-19 Access | Only the recorded original lender may sign to claim an unclaimed repayment entitlement. Payment and consumption of the entitlement are atomic; receipt possession and burning are not required. | UC-08 | Wrong signer fails with Unauthorized even if holding the receipt; original lender can claim without it; repeat claim fails. |
| REQ-20 Behaviour | Anyone may mark an unpaid Active loan Defaulted only when on-chain Unix time is strictly greater than maturity. | UC-09 | At maturity default fails; one second after it succeeds; failed marking moves no assets; Repaid loans cannot default. |
| REQ-21 Behaviour | Successful repayment transitions Active to Repaid atomically, releases collateral, and preserves the account for lender claims. Account closure is a separate action. | UC-07, UC-08, UC-16 | Repaid rejects further repayment, drawdown and default; claim_repay remains available. |
| REQ-22 Behaviour | Only the deployment-authorized bootstrap admin may initialize a market once; origination requires initialized valid configuration. | UC-11, UC-01, UC-03, UC-05 | Unauthorized first initialization and reinitialization fail. No origination against an uninitialized market. |
| REQ-23 Access | Only admin may change current fee, maximum LTV, buffer or pause. Other limits, timing and identities are immutable per market. Accepted debt terms never change. | UC-11 | Fee changes affect future acceptance only; funding applies current LTV/buffer without repricing accepted debt; identity/limit rotation fails even for admin. |
| REQ-24 Access | The program shall only allow the borrower who has deposited the collateral to draw down the loan | UC-06 | When the request is valid and the oracle is not stale and the loan is funded, the program shall allow the borrower to draw down the loan |
| REQ-25 Behaviour | At or after the 24-hour drawdown deadline, borrower or original lender may independently refund an undrawn Funded loan: principal to original lender, collateral to borrower, entitlement extinguished, state Refunded. | UC-14 | Either party succeeds without the other signing or presenting a receipt; before deadline fails; repeat refund fails. No interest or fee is charged. |
| REQ-26 Behaviour | In Liquidated, borrower may claim recorded surplus once, with no expiry and in either claim order. | UC-15 | Lender claiming first cannot block surplus. Zero surplus is resolved automatically. Last resolved obligation permits Settled. |
| REQ-27 Rule | Quoting, acceptance, funding, drawdown and liquidation require the pinned healthy TestOracle observation, checked against current chain time. | UC-01, UC-02, UC-03, UC-05, UC-06, UC-09, UC-12 | Age 300 seconds is valid; 301 fails. Wrong feed, zero/future price data or confidence above 1% fails. Repayment/refund/claims/cleanup/default marking do not require oracle health. |
| REQ-28 Rule | Initialization and permitted updates validate the fixed devnet profile and numeric bounds below; all configuration changes are atomic. | UC-11 | Invalid bounds, fee above its configured maximum, LTV/buffer above 10,000 bps, wrong mint/program/decimals or identity mutation fail without changes. |
| REQ-29 Rule | Every instruction shall validate its authorization, accounts, inputs, and allowed state; unsuccessful instructions shall leave program state and token balances unchanged. Consumed claims and completed transitions cannot execute twice. | UC-01 through UC-17, where applicable | Wrong signer/account/mint, invalid state, arithmetic failure, insufficient funds, or failed CPI rejects atomically. Repeated successful transfers or claims cannot pay twice. |
| REQ-30 Behaviour | Sale from Defaulted records actual USDC proceeds and allocates lender principal, lender interest, fee, then surplus; enter Liquidated if claims remain, otherwise Settled. | UC-09 | Failed sale or proceeds below minimum leaves Defaulted and assets unchanged. Successful sale cannot repeat; allocations sum to actual proceeds. Zero entitlements resolve automatically. |
| REQ-31 Access | In Liquidated, only the original lender may sign to claim positive recorded recovery once, independently of borrower surplus and with no expiry. Zero recovery is resolved automatically during liquidation. | UC-10 | Transferred receipt grants no claim; destroyed receipt cannot block payment. Zero recovery needs neither signature nor burn. Last resolved obligation permits Settled. |
| REQ-36 Rule | Every request/loan lifecycle-changing instruction validates current state against the transition table; non-loan updates use their own validation contracts. | UC-01 through UC-16 | Any request/loan lifecycle transition absent from the table fails atomically with InvalidState. Market configuration and oracle updates follow their own validation contracts. |
| REQ-37 Behaviour | Successful drawdown alone activates a Funded loan and sets maturity to drawn_at + duration_seconds. | UC-06 | Failed USDC transfer leaves Funded and maturity unset; successful drawdown enters Active. |
| REQ-38 Rule | Drawdown occurs at most once, strictly before its deadline. | UC-06, UC-14 | Before deadline succeeds once; at or after deadline fails; refund is eligible at equality. |
| REQ-39 Rule | Active loans never return to origination states or enter Cancelled/Refunded. | UC-06, UC-07, UC-09 | Attempts to fund, cancel, or refund an Active loan fail. |
| REQ-40 Rule | Repayment and default settlement are mutually exclusive. Repayment requires Active and now <= maturity; default marking requires Active and now > maturity; sale requires Defaulted. | UC-07, UC-09 | At maturity only repayment is eligible; after maturity repayment fails even before mark_default executes. |
| REQ-41 Rule | Cancelled, Refunded and Settled records cannot reopen. Claims in Repaid/Liquidated do not resume borrowing. | UC-04, UC-08, UC-10, UC-14, UC-15 | Repeated terminal transitions fail; independent outstanding claims remain executable. |
| REQ-42 Rule | Close terminal records only after all entitlements/fees/collateral obligations resolve; sweep remaining configured vault assets to borrower ATAs, then close empty vaults to recorded rent payers. | UC-16 | Outstanding claims block cleanup. Donations alone do not permanently block cleanup. User ATAs/receipt mints remain independent; caller cannot redirect tokens or rent. |
| REQ-43 Rule | Receipts are transferable informational tokens, not bearer claims; transfer or destruction cannot change entitlement, refund eligibility or account closure. | UC-05, UC-08, UC-10, UC-14, UC-16 | A recipient of a transferred receipt cannot claim; the original lender remains eligible without a receipt. No secondary trading feature is provided. |
| REQ-44 Access | Each loan/request must be bound to its originating market, and each loan to its one accepted request; validate program ownership, PDA derivation and stored relationships. | UC-01, UC-03 through UC-10, UC-14 through UC-16 | Substitute a different market/request/loan and fail atomically, even for the same borrower. |
| REQ-45 Rule | Each loan has a separate collateral vault, USDC vault and program-controlled authority derived from its identity; no admin withdrawal override. | UC-03 through UC-10, UC-14 through UC-16 | Other-loan vaults and wrong mint/program/authority fail; admin signature cannot bypass custody constraints. |
| REQ-46 Rule | Each token mint and account must use its configured canonical token program: Token-2022 collateral, classic SPL USDC/receipts. | UC-03 through UC-10, UC-11, UC-14 through UC-16 | Substituted program, unsupported mint/program pairing or wrong decimals fails before token movement. |
| REQ-47 Rule | Borrower, lender and treasury payouts use the recorded recipient's canonical ATA for the configured mint and token program, validating address, token-account authority, mint and program owner. | UC-04, UC-06 through UC-10, UC-14, UC-15 | Another account is rejected even if owned by the recipient; wrong token-account authority also fails even at the expected address. |
| REQ-48 Behaviour | Acting signer pays required account creation and missing payout ATAs, including terminal cleanup; no separate sponsor role. | UC-01, UC-03 through UC-11, UC-14 through UC-17 | Refund/claim/cleanup creates missing destination ATAs without recipient co-signature. Insufficient payer funds or invalid existing accounts rolls back the complete action. |
| REQ-49 Rule | Treasury wallet is fixed at initialization and fees go only to its canonical configured USDC ATA. | UC-07, UC-09, UC-11 | Treasury substitution and rotation are rejected. Missing treasury ATA may be created by the acting signer; failed fee transfer rolls back the financial action. |
| REQ-50 Rule | Enforce positive collateral, principal/duration/rate bounds and configured caps before acceptance/funding; request IDs and all arithmetic use checked integer operations. | UC-01, UC-03, UC-05, UC-11 | Test every bound at minus one, equality and plus one; zero/overflow rejects without state change. |
| REQ-51 Rule | Calculate valuation, whole-term interest, principal-based fee, repayment and proceeds floor using the exact integer formulas and rounding order below. | UC-02, UC-03, UC-07, UC-09, UC-12 | No floats; multiplication overflow/downcast failure rejects. A 100 Mock USDC principal at 100 bps interest and 50 bps fee owes 101.5. |
| REQ-52 Behaviour | Acceptance recomputes TermsV1, compares all expected fields exactly, transfers exact recorded collateral and stores immutable accepted terms. | UC-02, UC-03, UC-05 | Any stale/different expected term fails atomically; later fee changes cannot alter an accepted loan. No separate quote account or expiry. |
| REQ-53 Access | Only the pinned publisher may update the lending-program-owned TestOracle; use chain publication time and reject invalid observations without replacing the prior one. | UC-11, UC-13 | Wrong signer/feed fails; publisher cannot supply a timestamp; failed update preserves price/confidence/publication time. |
| REQ-54 Rule | Liquidation uses only the pinned executable test swap program and venue/reserves and enforces max(caller minimum, floor(fresh unbuffered oracle value * 9500 / 10000)). | UC-09 | Below-floor output, stale oracle, wrong venue/reserves/program or insufficient inventory fails atomically. There is no bypass/fallback. |
| REQ-55 Rule | Sell exactly recorded collateral and measure proceeds as the loan USDC balance increase during the swap, before fee distribution. | UC-09 | Pre-existing USDC donations are excluded; collateral/USDC exact transfer postconditions and the settlement waterfall preserve financial conservation. |
| REQ-56 Rule | After funding, drawdown checks fresh oracle and custody/profile but cannot resize terms or add another LTV gate. | UC-06 | Valid funded loan may draw despite price/LTV changes if its other guards pass. Stale feed, changed mint profile or absent collateral fails. |
| REQ-57 Rule | Unsolicited tokens never increase principal, eligible collateral, repayment/recovery/surplus entitlements or recorded sale proceeds. | UC-03 through UC-10, UC-14 through UC-16 | Donate to either vault before/after each lifecycle action; recorded contractual amounts remain unchanged except legitimate settlement. |
| REQ-58 Behaviour | After cancellation/refund/full settlement, anyone may sweep leftover configured vault tokens as borrower gifts and close resolved protocol accounts atomically. | UC-16 | Canonical borrower destinations only; no donor refund rights. Transfer failure leaves records/vaults intact; no sweep while claims remain. |
| REQ-59 Rule | Acceptance/funding/drawdown require the original mock mint profile. Recovery paths may return/sell existing collateral using pinned mint/program/authority and exact transfer checks despite issuer-authority changes. | UC-03 through UC-09, UC-14, UC-16 | Authority/profile change blocks new exposure; authority change alone cannot block a possible collateral return. Incompatible token CPI rolls back; no new extension integration/bypass. USDC-only claims stay available. |
| REQ-60 Rule | Use versioned market identities, monotonically allocated market request IDs and one request-derived loan; IDs cannot be reused after closure. | UC-01, UC-03, UC-11, UC-16 | Wrong expected request counter or checked counter overflow fails. Closing request/loan never decrements or closes the market counter. |
| REQ-61 Rule | Only fee/LTV/buffer/pause are mutable configuration parameters in a market; feed/publisher/venue/program/operator/treasury identities and all other limits/timing are pinned. | UC-11 | Unauthorized changes or forbidden rotation fail; old accepted debt remains exact while funding eligibility uses current LTV/buffer. |
| REQ-62 Behaviour | The operator-authorized test venue initializes separate reserves and deterministic pricing, permits only authorized price updates, and swaps real mock tokens atomically at its stored price. | UC-17, UC-09 | Output is floor(input collateral * venue price / 1e6); price zero is permitted, insufficient reserves fails; no fabricated recovery or protocol lending pool. |
| REQ-63 Behaviour | Record principal and interest shortfalls as lender loss, resolve zero entitlements automatically, and never create a protocol liability for unrecovered debt. | UC-09, UC-10, UC-15 | Zero recovery needs no lender signature/burn; fee is paid only after lender principal/interest; full resolution permits direct Settled. |

## Validation and failure contract

All handlers validate current state, authenticated signer, record/program ownership, PDA derivation and stored relationships, pinned mints/programs and destinations, bounds and checked arithmetic before side effects. Exact transfer/receipt postconditions are checked before committing. A Solana transaction must roll back **all** CPIs and record changes if any operation or postcondition fails; transaction fees are outside unchanged-token-balance assertions. Rule requirements require random instruction-sequence tests checking every scoped rule after each attempted instruction, including failures, as mandated in AGENTS.md.

| ID | Contract | Error categories / requirement trace |
| :---- | :---- | :---- |
| V-01 | Bootstrap-only initialization once; immutable profile identities/limits; only fee/LTV/buffer/pause update | Unauthorized, MarketAlreadyInitialized, InvalidConfiguration; REQ-22, REQ-23, REQ-28, REQ-61 |
| V-02 | Six-decimal checked integer valuation, caps, whole-term interest, fee and repayment; floor each stage | InvalidAmount, LtvExceeded, ArithmeticError; REQ-13, REQ-14, REQ-50, REQ-51 |
| V-03 | Duration/term rate bounds and exact immutable TermsV1 acceptance/funding expectation | InvalidDuration, InvalidInterestRate, TermsMismatch; REQ-50, REQ-51, REQ-52 |
| V-04 | Funding before deadline; drawdown strictly before deadline, refund at/after; checked timestamps | RequestExpired, DrawdownExpired, DrawdownWindowOpen, ArithmeticError; REQ-25, REQ-37, REQ-38 |
| V-05 | TestOracle belongs to market/program, price 1..max, publication <= now, age <= 300, confidence * 10,000 <= price * 100 | OracleUnavailable, OracleInvalid, OracleStale, Unauthorized; REQ-27, REQ-53 |
| V-06 | Pause blocks create_request, accept_and_deposit, fund_loan only; valid existing operations remain available | MarketPaused, MarketNotInitialized; REQ-22, REQ-23 |
| V-07 | Active repayment at/before maturity, exact full due, atomic collateral release; no partial/excess debit | InvalidState, RepaymentExpired, InvalidRepaymentAmount; REQ-18, REQ-21, REQ-40 |
| V-08 | Default marking needs no oracle; sale requires Defaulted, fresh oracle, pinned venue and actual proceeds >= effective_min | InvalidState, LoanNotMatured, InvalidVenue, InsufficientProceeds; REQ-20, REQ-30, REQ-54, REQ-55 |
| V-09 | Original lender signs positive claims, borrower signs surplus; independent flags, no expiry or receipt dependency | Unauthorized, AlreadyClaimed, NoSurplus, InvalidState; REQ-19, REQ-26, REQ-31, REQ-43 |
| V-10 | Program-owned market/request/loan records linked by exact PDAs and stored identities; new exposure profile validation | InvalidAccount, InvalidMint, InvalidTokenProgram, CollateralNotSecured, InvalidCollateralProfile; REQ-44, REQ-45, REQ-46, REQ-59, REQ-60 |
| V-11 | Distinct receipt mint, classic SPL, zero decimals, supply one at funding, mint authority None afterward | InvalidReceiptMint, InvalidState; REQ-17, REQ-43 |
| V-12 | Canonical recipient ATAs, actor pays creation, protocol-account rent to stored payer; terminal sweep only after claims resolve | InvalidDestination, OutstandingObligations, InvalidAccount; REQ-42, REQ-47, REQ-48, REQ-58 |
| V-13 | Mock profile admits no optional mint extensions and only base/ImmutableOwner collateral token accounts for new exposure; exits enforce exact movements without authority-profile gating | InvalidCollateralProfile, token CPI/postcondition failures; REQ-46, REQ-59 |

Wrong state is rejected before action-specific timing errors. Common account/mint/program/arithmetic errors supplement each handler's listed errors; token/venue failures propagate atomically. No cached Fresh status can bypass current-time validation. Operational counters and lifecycle data still change through their authorized handlers; configuration immutability does not prohibit these updates. No oracle is required for cancel/refund/repay/claim/cleanup/default marking. Missing or invalid oracle blocks new quotes and sale; a failed publication leaves the previous observation intact.

## State machine and settlement

| Current lifecycle state / record | Action | Guard and atomic result |
| :---- | :---- | :---- |
| No request | create_request | Allocate current market request_seq, increment checked, create Open immutable request |
| Open request | accept_and_deposit | Borrower confirms recomputed TermsV1; escrow Q; create one Accepted loan and mark request Accepted; funding_deadline = now + 604,800 |
| Open request | close_request | Borrower marks draft Cancelled; no collateral movement |
| Accepted loan | close_request | Borrower returns Q, marks request/loan Cancelled; allowed after funding expiry too |
| Accepted loan | fund_loan | now < funding_deadline; current LTV/buffer and profile valid; transfer P, issue receipt; Funded; funded_at = now, draw_deadline = now + 86,400 |
| Funded | draw_down | now < draw_deadline; current feed/profile/custody valid; transfer P; Active; drawn_at = now, maturity = now + duration_seconds |
| Funded | refund_expired | now >= draw_deadline; either party signs alone; P to original lender, Q to borrower; extinguish obligation; Refunded |
| Active | repay | now <= maturity; collect stored P + interest + fee; pay fee, return Q; Repaid with lender claim preserved |
| Active | mark_default | now > maturity; anyone may mark Defaulted; no token movement |
| Defaulted | settle_default | Original lender executes real-token swap, verifies exact input/output and floor, allocates actual proceeds and pays fee; Liquidated if claims remain, otherwise Settled |
| Repaid | claim_repay | Original lender signs; pay and consume recorded lender entitlement; Settled after obligations resolve |
| Liquidated | claim_proceeds / claim_surplus | Entitled party signs; pay once, in either order; remain Liquidated until all obligations resolve, then Settled |
| Cancelled / Refunded / Settled | close_resolved | Anyone pays needed borrower ATA creation; sweep remaining configured tokens to borrower, close empty created vaults and associated request/loan to stored rent payers |

No Open-request expiry; only accepted-offer funding expiry. Requests/terms cannot be edited; cancel and create a new request to change them. Active loans cannot return to origination, cancel or refund. Terminal records never reopen. The market and its sequence counter are never closed by loan cleanup; identifiers are never reused. Receipt transfer/destruction neither moves entitlement nor blocks payout/closure. An inaccessible wallet with positive entitlement can still leave a claim outstanding; no administrative claim recovery or expiry exists.

Repayment initializes `lender_entitlement = principal + interest`, `lender_resolved = false`, `surplus = 0`, `surplus_resolved = true`; fee/collateral obligations resolve atomically. Refund resolves financial obligations only after P/Q return. Claim transfers exactly its recorded amount and sets its resolution flag in the same transaction. Amount fields are historical allocations and flags prevent second payment; no raw-balance-based recalculation.

For actual swap recovery S, before paying fees:

```text
principal_paid = min(S, principal)
interest_paid  = min(S - principal_paid, interest)
fee_paid       = min(S - principal_paid - interest_paid, agreed_fee)
surplus        = S - principal_paid - interest_paid - fee_paid
lender_entitlement = principal_paid + interest_paid
principal_loss = principal - principal_paid
interest_loss  = interest - interest_paid
```

Fee transfer to the pinned treasury is part of the sale transaction. Unallocated protocol fee is waived, not an outstanding claim. Principal/interest shortfalls are lender loss, not an outstanding protocol-funded claim. A zero-proceeds sale is valid only when effective_min is also zero (for example after current oracle valuation rounds to zero); otherwise it fails like any below-floor sale. Zero recovery/surplus marks that monetary entitlement resolved automatically, without signatures, transfers or receipt burn. No late fee/additional interest accrues. Financial conservation: actual recovered proceeds = paid fees + historical lender allocation + historical borrower surplus; paid/remaining allocation status follows flags. All entitlements and fees must resolve before cleanup. Store fee_resolved only after the required fee transfer succeeds or the allocated fee is zero; cancel/refund resolve it with no fee due. Settlement/cleanup readiness is derived from lender_resolved, surplus_resolved, fee_resolved and collateral_resolved, never a caller-provided boolean.

Donations are never part of recorded collateral or debt. Normal repayment/cancel/refund returns only Q; sale consumes only Q. Measure S from `USDC_after_swap - USDC_before_swap`, before paying treasury, so earlier USDC donations are excluded. Remaining configured collateral/USDC becomes a borrower gift only during terminal cleanup. Other-mint token accounts or independently held receipts are not protocol vaults and are not swept/closed by that operation.

## Oracle, collateral and test venue contracts

The lending program owns one `TestOracle` PDA per market. IX-01 creates it with initial price 125,000,000 quote units, confidence 0 and publication time from Clock. IX-06 requires the pinned publisher, validates new price/confidence, and assigns publication time itself; there is no caller timestamp or external production-feed signature path. Every use authenticates market association, PDA and program owner. Freshness/health is computed from stored data and current Clock; a publisher must republish after age 300 seconds. A failed update cannot overwrite a previously usable observation.

For new exposure (acceptance, funding, drawdown), require collateral mint owner = Token-2022, decimals = 6, mint authority = pinned mock issuer, no freeze authority and no optional mint extensions. Require collateral token-account authority/mint/program and allowed account extensions (none or ImmutableOwner). Mock USDC uses classic SPL, six decimals, expected issuer and no freeze authority at setup/new funding. There are no transfer restrictions on informational receipts; initialize their freeze authority None and mint exactly one before revoking mint authority.

Recovery operations (cancel/refund/repay/sale/terminal sweep) do not require issuer authority to remain unchanged. They still enforce pinned mint/program, expected vault authority, recorded quantities and exact source debit/destination credit through ordinary checked token transfers. Do not forward arbitrary extension/hook accounts or add support for new extensions. If ordinary transfer or exact postconditions cannot succeed, the entire operation fails and remains retryable. USDC-only claims are independent of collateral profile/oracle. Mint supply changes never change contractual loan amounts.

The separate **test swap program** owns `TestVenue` and its reserves. Its program ID and venue address are pinned in Market; the lending program validates executable program ID, venue owner/discriminator and all fields/reserve derivations before CPI. The venue is initialized by the deployment-authorized operator, starts at price 125,000,000 and accepts operator-signed price updates from zero through 1,000,000,000,000 quote units. There is no separate venue-price freshness requirement; the lending program independently enforces the fresh-oracle floor on every sale.

The lending CPI takes exact recorded Q and effective_min, and pins its output to the loan USDC vault. The venue requires source collateral authority to sign (the lending program signs with its loan authority PDA) and verifies the mint/program of sources, destinations and reserves. Direct users of the test venue may exchange their own mock assets; only the lending caller establishes loan-specific destination authorization. Atomically transfer Q into venue collateral reserve and venue_output from venue USDC reserve into the loan vault; reject insufficient inventory or below-minimum output. Lending then verifies actual source debit/USDC increase and computes S. Venue inventory is separate from individual lender vaults. Operator tops up reserves using ordinary mock mint/transfer operations; no lending admin can seize a loan vault or bypass the sale floor.

Auxiliary test-program instruction IDs are a separate namespace:

| ID | Handler / arguments | Signer, accounts and effect | Requirements |
| :---- | :---- | :---- | :---- |
| VX-01 | init_venue(venue_id) | Authorized operator/payer; create TestVenue, authority and both reserve PDAs, validate pinned mock mints/programs, set initial price and immutable identities | REQ-28, REQ-29, REQ-46, REQ-62 |
| VX-02 | set_price(price_units) | Stored operator; only price changes; out-of-range values reject | REQ-29, REQ-62 |
| VX-03 | swap(collateral_units, minimum_out) | Source authority signer; venue/config, collateral source, USDC destination, reserves, mints and programs; exact checked transfers, floor output calculation, no partial success | REQ-29, REQ-46, REQ-51, REQ-62 |

## Account identities, ownership and rent

All numeric PDA seeds are unsigned u64 little-endian bytes. Use canonical `find_program_address` bumps; store and verify them, never accept an arbitrary caller bump. Lending PDAs derive under the lending program; venue PDAs derive under the test swap program.

| Account | Seeds | Creation / lifetime |
| :---- | :---- | :---- |
| Market | `[b"market", market_id_le]` | Bootstrap chooses explicit unused version ID; never closed/reinitialized |
| TestOracle | `[b"oracle", market]` | IX-01; lifetime of market |
| LoanRequest | `[b"request", market, request_id_le]` | IX-04; IDs start at 0, allocate from permanent market counter |
| Loan | `[b"loan", request]` | IX-05; exactly one per accepted request |
| Loan authority | `[b"vault_authority", loan]` | Address-only signer PDA; no separate allocated/rent-bearing account |
| Collateral vault | `[b"collateral_vault", loan]` | IX-05; Token-2022 account with ImmutableOwner and loan authority |
| USDC vault | `[b"usdc_vault", loan]` | IX-08; classic SPL account with loan authority |
| Receipt mint | `[b"receipt", loan]` | IX-08; classic SPL mint, initial authority is loan authority; no future minting |
| TestVenue | `[b"venue", venue_id_le]` | VX-01; operator chooses unused venue version; not loan cleanup |
| Venue authority | `[b"venue_authority", venue]` | Address-only signer PDA under test swap program |
| Venue reserves | `[b"collateral_reserve", venue]`, `[b"usdc_reserve", venue]` | VX-01; owning token program appropriate to mint; authority = venue authority |

`create_request` includes expected_request_id: require equality with market.request_seq, derive that request and increment checked in the same transaction. Wrong counter causes a retry after rereading state; clients cannot choose old IDs. Loan/request closure never decrements the counter. Market version/config and lending/test-swap program IDs are recorded in the deployment manifest. A new market can use the same assets with a new market_id; no global loan counter is needed.

Validate record owner/discriminator/schema version; request.market, loan.market/request/borrower; request.loan association; each supplied vault/mint/PDA/authority; and every CPI program. Stored keys alone are not authorization. A PDA with the right address but wrong program owner, token-account authority, mint or data shape is rejected. Two loans sharing a borrower cannot substitute accounts. No admin withdrawal override exists.

Borrower, lender and treasury **payouts** use canonical ATAs derived from recipient wallet, mint and that mint's token program via the canonical Associated Token Program. Validate address, token-account authority, mint and program owner. Sources may be any correctly authorized matching token accounts; the payout-only ATA rule does not impose a new source restriction. User source delegates must not replace the required borrower/original-lender financial signer.

Acting signer pays required creation and missing payout ATAs; no separate sponsor role. Original lender funds USDC vault/receipt creation; borrower funds request/loan/collateral vault; bootstrap funds market/oracle; venue operator funds venue/reserves; caller funds cleanup recipient ATA creation. Missing recipient ATAs can be created idempotently without recipient co-signature. Existing invalid accounts are rejected, not reinitialized.

Return protocol-record/vault rent only to the corresponding recorded payer, including when borrower and lender differ. Recipient-owned ATAs follow their normal closure rules; paying for someone else's ATA gives no reimbursement right. IX-17 leaves user ATAs and independently owned informational receipt mint/accounts intact. No rent-bearing account is created for address-only signer PDAs.

## Instruction contracts

Existing IX IDs are retained. The common validation/ownership/rent contracts apply to all listed handlers. The `market` and its identities are read-only unless a handler explicitly initializes/updates it or allocates request_seq. All financial records/vaults/destinations changed by a handler are mutable. Clock is read on-chain; no client-supplied time. Canonical System/Associated Token Programs accompany account creation; appropriate pinned token programs/mints accompany every token CPI. Per-handler errors below supplement common errors.

### IX-01 · init_market

* **Arguments:** market_id: u64, limits: InitLimitsV1
* **Implements:** REQ-22, REQ-23, REQ-28, REQ-44, REQ-46, REQ-49, REQ-53, REQ-60, REQ-61
* **Use cases:** UC-11
* **Signer:** Deployment-authorized bootstrap operator/payer
* **Accounts:** Bootstrap (signer/mutable), Market and TestOracle PDAs (init), pinned mock mints/programs, issuer/publisher/treasury identities, pinned executable test-swap program and initialized TestVenue/reserves, System Program. Validate manifest identities, venue fields/owner/PDAs, mock profiles and tighter limits.
* **Behavior:** Create Market/TestOracle, request_seq=0, apply initial fee/LTV/buffer/pause values, authenticate all immutable identities and initial feed observation.
* **CPIs:** System creation for Market/TestOracle; no token transfer.
* **Errors:** Unauthorized, MarketAlreadyInitialized, InvalidConfiguration, InvalidMint, InvalidTokenProgram, InvalidVenue

### IX-02 · set_market_params

* **Arguments:** fee_bps: u16, max_ltv_bps: u16, volatility_buffer_bps: u16, paused: bool
* **Implements:** REQ-23, REQ-28, REQ-61
* **Use cases:** UC-11
* **Signer:** Stored admin
* **Accounts:** Admin signer and mutable Market.
* **Behavior:** Only the four named mutable fields change atomically; bounds enforced, accepted loans untouched.
* **CPIs:** None.
* **Errors:** Unauthorized, InvalidConfiguration

### IX-03 · set_paused

* **Arguments:** paused: bool
* **Implements:** REQ-23, REQ-61
* **Use cases:** UC-11
* **Signer:** Stored admin
* **Accounts:** Admin signer and mutable Market.
* **Behavior:** Set pause idempotently; no other field changes.
* **CPIs:** None.
* **Errors:** Unauthorized

### IX-04 · create_request

* **Arguments:** expected_request_id: u64, collateral_amount: u64, principal: u64, term_rate_bps: u16, duration_seconds: u64
* **Implements:** REQ-13, REQ-14, REQ-22, REQ-27, REQ-28, REQ-29, REQ-36, REQ-44, REQ-50, REQ-51, REQ-60
* **Use cases:** UC-01, UC-02, UC-12
* **Signer:** Borrower/payer
* **Accounts:** Borrower signer/mutable, mutable Market counter, pinned TestOracle, new request PDA, collateral/USDC mints for profile/decimal validation, System Program.
* **Behavior:** Unpaused initialized market, valid inputs and fresh feed; calculate preview eligibility, reject over-cap principal, allocate current counter checked and create immutable Open request.
* **CPIs:** System request-account creation.
* **Errors:** MarketPaused, RequestIdMismatch, InvalidAmount, InvalidDuration, InvalidInterestRate, LtvExceeded, oracle errors, ArithmeticError

### IX-05 · accept_and_deposit

* **Arguments:** expected_terms: TermsV1
* **Implements:** REQ-13, REQ-14, REQ-27, REQ-29, REQ-36, REQ-39, REQ-44, REQ-45, REQ-46, REQ-50, REQ-51, REQ-52, REQ-57, REQ-59
* **Use cases:** UC-03, UC-12
* **Signer:** Recorded borrower/payer
* **Accounts:** Borrower signer/mutable, Market, pinned TestOracle, mutable Open request, new Loan and collateral-vault PDAs, loan authority PDA, borrower collateral source, collateral mint/Token-2022, System Program.
* **Behavior:** Recompute/compare every term, check current LTV/profile, transfer exact Q; request Accepted, Loan Accepted, accepted_at and funding_deadline stored. Planned USDC/receipt PDA addresses may be derived but accounts are not created yet.
* **CPIs:** Create Loan/collateral vault with ImmutableOwner; Token-2022 transfer_checked from borrower source. Verify exact source debit/vault credit.
* **Errors:** Unauthorized, MarketPaused, InvalidState, TermsMismatch, LtvExceeded, InvalidCollateralProfile, oracle/input errors

### IX-06 · refresh_oracle

* **Arguments:** price_units: u64, confidence_units: u64
* **Implements:** REQ-27, REQ-29, REQ-53
* **Use cases:** UC-13
* **Signer:** Pinned publisher
* **Accounts:** Publisher signer, Market, mutable TestOracle PDA.
* **Behavior:** Validate publisher/owner/market and observation bounds; assign published_at from Clock and update atomically. Allowed while paused; invalid update preserves prior observation.
* **CPIs:** None; this is the authenticated test feed, not a production-oracle CPI.
* **Errors:** Unauthorized, InvalidAccount, OracleInvalid

### IX-07 · close_request

* **Arguments:** none
* **Implements:** REQ-15, REQ-29, REQ-36, REQ-39, REQ-44, REQ-45, REQ-47, REQ-48, REQ-57, REQ-59
* **Use cases:** UC-04
* **Signer:** Recorded borrower/payer
* **Accounts:** Borrower signer/mutable, Market, mutable request; for Accepted also its mutable Loan, collateral vault/mint/Token-2022/authority and borrower collateral ATA; System/Associated Token Programs if ATA creation needed. Draft branch omits loan/token accounts.
* **Behavior:** Cancel Open draft without transfer, or Accepted unfunded loan with exact Q return and both records Cancelled. Never funded loan. Does not close records or distribute donated excess; IX-17 does that after obligations resolve.
* **CPIs:** Accepted branch creates missing borrower ATA and returns exactly Q.
* **Errors:** Unauthorized, InvalidState, collateral/token errors

### IX-08 · fund_loan

* **Arguments:** expected_terms: TermsV1
* **Implements:** REQ-14, REQ-17, REQ-27, REQ-29, REQ-36, REQ-39, REQ-44, REQ-45, REQ-46, REQ-48, REQ-50, REQ-52, REQ-57, REQ-59
* **Use cases:** UC-05
* **Signer:** Funding lender/payer
* **Accounts:** Lender signer/mutable, Market, pinned TestOracle, associated request and mutable Accepted Loan, collateral vault/mint for custody/profile, new USDC vault, lender USDC source, USDC mint/classic SPL, new receipt mint and lender receipt ATA, loan authority, System/Associated Token Programs.
* **Behavior:** Accepted, before deadline, unpaused; compare stored terms; current LTV/buffer and mock profile valid; create debt vault/receipt; principal transfer and receipt issuance atomic; record original lender/payers/bumps, Funded and draw deadline. Do not recalculate accepted interest/fee.
* **CPIs:** Classic SPL transfer_checked P; initialize zero-decimal receipt with freeze authority None, mint one using loan authority, revoke mint authority.
* **Errors:** InvalidState, MarketPaused, RequestExpired, TermsMismatch, LtvExceeded, InvalidCollateralProfile, oracle/token errors

### IX-09 · draw_down

* **Arguments:** expected_terms: TermsV1
* **Implements:** REQ-16, REQ-24, REQ-27, REQ-29, REQ-36, REQ-37, REQ-38, REQ-39, REQ-45, REQ-47, REQ-48, REQ-56, REQ-59
* **Use cases:** UC-06
* **Signer:** Recorded borrower/payer
* **Accounts:** Borrower signer/mutable, Market, pinned TestOracle, mutable Loan, both vaults and configured mints/programs, loan authority, borrower USDC ATA, System/Associated Token Programs.
* **Behavior:** Funded, before deadline, expected terms match, fresh feed, recorded Q secured and original profile valid; no LTV gate; transfer exact P, then Active/drawn_at/maturity. Allowed while paused.
* **CPIs:** Create missing USDC ATA; classic SPL transfer_checked P, verify exact debit/credit.
* **Errors:** Unauthorized, InvalidState, DrawdownExpired, TermsMismatch, CollateralNotSecured, InvalidCollateralProfile, oracle/token errors

### IX-10 · refund_expired

* **Arguments:** none
* **Implements:** REQ-25, REQ-29, REQ-36, REQ-38, REQ-39, REQ-45, REQ-47, REQ-48, REQ-57, REQ-59
* **Use cases:** UC-14
* **Signer:** Recorded borrower or original lender independently; actor pays
* **Accounts:** Caller signer/mutable, Market, mutable Funded Loan, both vaults/mints/programs, loan authority, original lender USDC ATA and borrower collateral ATA, System/Associated Token Programs. No other party signature or receipt.
* **Behavior:** At/after deadline, never drawn; return P and Q exactly and mark financial/collateral obligations resolved, Refunded. No interest/fee or oracle/profile-equality gate.
* **CPIs:** Create missing ATAs; checked classic SPL and Token-2022 transfers; no receipt CPI.
* **Errors:** Unauthorized, InvalidState, DrawdownWindowOpen, token/postcondition errors

### IX-11 · repay

* **Arguments:** none
* **Implements:** REQ-18, REQ-21, REQ-29, REQ-36, REQ-40, REQ-45, REQ-47, REQ-48, REQ-49, REQ-51, REQ-57, REQ-59
* **Use cases:** UC-07
* **Signer:** Recorded borrower/payer
* **Accounts:** Borrower signer/mutable, Market, mutable Active Loan, borrower USDC source, both vaults/mints/programs, treasury USDC ATA, borrower collateral ATA, loan authority, System/Associated Token Programs.
* **Behavior:** Active at/before maturity, exact stored due; principal+interest into loan vault, stored fee to treasury, Q returned; Repaid with lender entitlement. Oracle/profile-equality independent and available while paused; every movement must succeed exactly.
* **CPIs:** Create needed ATAs; checked transfers. Zero fee requires no fee transfer.
* **Errors:** Unauthorized, InvalidState, RepaymentExpired, insufficient funds/token/postcondition errors

### IX-12 · claim_repay

* **Arguments:** none
* **Implements:** REQ-19, REQ-29, REQ-36, REQ-41, REQ-43, REQ-47, REQ-48
* **Use cases:** UC-08
* **Signer:** Original lender/payer
* **Accounts:** Original lender signer/mutable, Market, mutable Repaid Loan, USDC vault/mint/classic SPL/loan authority, lender USDC ATA, System/Associated Token Programs. No receipt/collateral/oracle accounts.
* **Behavior:** Pay positive unresolved lender allocation once, set lender_resolved; enter Settled when all financial obligations resolve.
* **CPIs:** Create ATA if absent; exact classic SPL transfer.
* **Errors:** Unauthorized, InvalidState, AlreadyClaimed, token/postcondition errors

### IX-13 · settle_default

* **Arguments:** min_proceeds: u64
* **Implements:** REQ-20, REQ-27, REQ-29, REQ-30, REQ-36, REQ-45, REQ-46, REQ-49, REQ-51, REQ-54, REQ-55, REQ-57, REQ-59, REQ-63
* **Use cases:** UC-09
* **Signer:** Original lender/payer
* **Accounts:** Lender signer/mutable, Market, pinned TestOracle, mutable Defaulted Loan, both vaults/mints/programs and loan authority, pinned executable test-swap program/TestVenue/venue authority/reserves, treasury USDC ATA, System/Associated Token Programs.
* **Behavior:** Fresh feed, Defaulted; compute effective_min independently; snapshot balances, invoke exact-Q swap, reload/verify exact input and USDC delta >= floor; allocate/record losses, pay allocated fee; Liquidated or directly Settled. Changed issuer authority alone is not an exit gate.
* **CPIs:** Signed VX-03 CPI with loan authority; treasury fee transfer if positive; all steps/postconditions atomic.
* **Errors:** Unauthorized, InvalidState, InvalidVenue, oracle errors, InsufficientProceeds, insufficient reserve/token/postcondition errors

### IX-14 · claim_proceeds

* **Arguments:** none
* **Implements:** REQ-29, REQ-31, REQ-36, REQ-41, REQ-43, REQ-47, REQ-48
* **Use cases:** UC-10
* **Signer:** Original lender/payer
* **Accounts:** Original lender signer/mutable, Market, mutable Liquidated Loan, USDC vault/mint/classic SPL/loan authority, lender USDC ATA, System/Associated Token Programs.
* **Behavior:** Pay positive unresolved recorded recovery once; zero recovery already resolved at sale; other claim remains independent; Settled if last obligation.
* **CPIs:** Create ATA if absent; exact classic SPL transfer; no receipt burn.
* **Errors:** Unauthorized, InvalidState, AlreadyClaimed, token/postcondition errors

### IX-15 · claim_surplus

* **Arguments:** none
* **Implements:** REQ-26, REQ-29, REQ-36, REQ-41, REQ-47, REQ-48
* **Use cases:** UC-15
* **Signer:** Borrower/payer
* **Accounts:** Borrower signer/mutable, Market, mutable Liquidated Loan, USDC vault/mint/classic SPL/loan authority, borrower USDC ATA, System/Associated Token Programs.
* **Behavior:** Pay positive unresolved recorded surplus once; zero surplus already resolved; independent claim order; Settled if last obligation.
* **CPIs:** Create ATA if absent; exact classic SPL transfer.
* **Errors:** Unauthorized, InvalidState, AlreadyClaimed, NoSurplus, token/postcondition errors

### IX-16 · mark_default

* **Arguments:** none
* **Implements:** REQ-20, REQ-29, REQ-36, REQ-40
* **Use cases:** UC-09
* **Signer:** Anyone
* **Accounts:** Caller signer, Market, mutable Loan; authenticate loan-market relationship.
* **Behavior:** Only Active and now > maturity; enter Defaulted without token/oracle dependency.
* **CPIs:** None.
* **Errors:** InvalidState, LoanNotMatured

### IX-17 · close_resolved

* **Arguments:** none
* **Implements:** REQ-29, REQ-36, REQ-41, REQ-42, REQ-45, REQ-47, REQ-48, REQ-57, REQ-58, REQ-59, REQ-60
* **Use cases:** UC-16
* **Signer:** Anyone; caller pays missing ATA creation
* **Accounts:** Caller signer/mutable, Market, cancelled request or terminal Loan with associated request, created vaults/mints/programs and loan authority, borrower collateral/USDC ATAs, recorded record/vault rent payers, System/Associated Token Programs. Omit vaults never created.
* **Behavior:** Require Cancelled/Refunded/Settled and all claims/fees/collateral obligations resolved; sweep remaining configured balances as borrower gifts; close zero vaults and records to their payers. Never close Market/TestOracle, user ATAs or receipt mint/accounts.
* **CPIs:** Create needed borrower ATAs; checked sweeps; close empty token vaults; close lending records. Any failure rolls entire cleanup back.
* **Errors:** InvalidState, OutstandingObligations, InvalidAccount, token/postcondition errors


## Account layouts and encoding

Lending records use Anchor's standard eight-byte account discriminator followed by Borsh fields **in the order below**. Account enums use one-byte variant indices in listed order; bool is one byte; Pubkey is 32 bytes; numeric fields use their stated fixed widths. Schema/terms version = 1. Reject unknown versions. Options use Borsh's one-byte tag plus value, with maximum space allocated upfront using `InitSpace`; no reallocations, unbounded collections or variable strings. `TermsV1` is a nested value/instruction argument without an account discriminator. Its ordered fields are the exact comparison contract; no hash-only or off-chain signature scheme.

```rust
use anchor_lang::prelude::*;

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, InitSpace)]
pub enum RequestStatus { Open, Accepted, Cancelled }

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, InitSpace)]
pub enum LoanState {
    Accepted, Funded, Active, Repaid, Defaulted, Liquidated, Cancelled, Refunded, Settled,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, InitSpace)]
pub struct TermsV1 {
    pub version: u8,
    pub collateral_amount: u64,
    pub principal: u64,
    pub term_rate_bps: u16,
    pub interest: u64,
    pub fee_bps: u16,
    pub fee: u64,
    pub duration_seconds: u64,
    pub repayment_total: u64,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, InitSpace)]
pub struct InitLimitsV1 {
    pub min_duration_seconds: u64,
    pub max_duration_seconds: u64,
    pub min_principal: u64,
    pub max_principal: u64,
    pub max_collateral: u64,
    pub max_term_rate_bps: u16,
    pub max_fee_bps: u16,
}

#[account]
#[derive(InitSpace)]
pub struct Market {
    pub schema_version: u8,
    pub market_id: u64,
    pub admin: Pubkey,
    pub mock_issuer: Pubkey,
    pub oracle_publisher: Pubkey,
    pub treasury_wallet: Pubkey,
    pub collateral_mint: Pubkey,
    pub usdc_mint: Pubkey,
    pub collateral_token_program: Pubkey,
    pub usdc_token_program: Pubkey,
    pub oracle: Pubkey,
    pub swap_program: Pubkey,
    pub venue: Pubkey,
    pub rent_payer: Pubkey,
    pub collateral_decimals: u8,
    pub usdc_decimals: u8,
    pub limits: InitLimitsV1,
    pub request_seq: u64,
    pub max_ltv_bps: u16,
    pub volatility_buffer_bps: u16,
    pub fee_bps: u16,
    pub paused: bool,
    pub oracle_max_age_seconds: u64,
    pub max_confidence_bps: u16,
    pub max_price_units: u64,
    pub min_proceeds_bps: u16,
    pub funding_window_seconds: u64,
    pub drawdown_window_seconds: u64,
    pub bump: u8,
}

#[account]
#[derive(InitSpace)]
pub struct TestOracle {
    pub schema_version: u8,
    pub market: Pubkey,
    pub publisher: Pubkey,
    pub rent_payer: Pubkey,
    pub price_units: u64,
    pub confidence_units: u64,
    pub published_at: i64,
    pub has_observation: bool,
    pub bump: u8,
}

#[account]
#[derive(InitSpace)]
pub struct LoanRequest {
    pub schema_version: u8,
    pub market: Pubkey,
    pub borrower: Pubkey,
    pub request_id: u64,
    pub collateral_amount: u64,
    pub principal: u64,
    pub term_rate_bps: u16,
    pub duration_seconds: u64,
    pub loan: Option<Pubkey>,
    pub rent_payer: Pubkey,
    pub status: RequestStatus,
    pub bump: u8,
}

#[account]
#[derive(InitSpace)]
pub struct Loan {
    pub schema_version: u8,
    pub market: Pubkey,
    pub request: Pubkey,
    pub borrower: Pubkey,
    pub original_lender: Option<Pubkey>,
    pub terms: TermsV1,
    pub collateral_vault: Pubkey,
    pub usdc_vault: Pubkey,
    pub vault_authority: Pubkey,
    pub receipt_mint: Option<Pubkey>,
    pub rent_payer: Pubkey,
    pub collateral_vault_rent_payer: Pubkey,
    pub usdc_vault_rent_payer: Option<Pubkey>,
    pub accepted_at: i64,
    pub funding_deadline: i64,
    pub funded_at: Option<i64>,
    pub drawn_at: Option<i64>,
    pub maturity: Option<i64>,
    pub draw_deadline: Option<i64>,
    pub state: LoanState,
    pub lender_entitlement: u64,
    pub lender_resolved: bool,
    pub surplus: u64,
    pub surplus_resolved: bool,
    pub fee_paid: u64,
    pub fee_resolved: bool,
    pub collateral_resolved: bool,
    pub principal_loss: u64,
    pub interest_loss: u64,
    pub sale_proceeds: u64,
    pub bump: u8,
    pub authority_bump: u8,
    pub collateral_vault_bump: u8,
    pub usdc_vault_bump: Option<u8>,
    pub receipt_mint_bump: Option<u8>,
}

#[account]
#[derive(InitSpace)]
pub struct TestVenue {
    pub schema_version: u8,
    pub venue_id: u64,
    pub operator: Pubkey,
    pub collateral_mint: Pubkey,
    pub usdc_mint: Pubkey,
    pub collateral_token_program: Pubkey,
    pub usdc_token_program: Pubkey,
    pub authority: Pubkey,
    pub collateral_reserve: Pubkey,
    pub usdc_reserve: Pubkey,
    pub rent_payer: Pubkey,
    pub price_units: u64,
    pub bump: u8,
    pub authority_bump: u8,
    pub collateral_reserve_bump: u8,
    pub usdc_reserve_bump: u8,
}
```

`init_market` receives `market_id`, immutable tighter test limits and pinned deployment accounts; standard fixed windows/health/ratio values above are stored without mutable setters. `max_fee_bps <= 1,000`, `max_term_rate_bps <= 10,000`, `max_duration_seconds <= 604,800`, `min_duration_seconds >= 60`, `min_principal >= 1,000,000`, `max_principal <= 10,000,000,000`, and `max_collateral <= 1,000,000,000,000`, with ordered nonzero ranges. Current LTV/buffer may span 0..10,000. Current fee cannot exceed the fixed configured maximum. Other public identities are validated against the deployment profile and created account derivations. The initial default market uses the full table values; local tests may use tighter markets within these bounds.

Optional keys/timestamps are unset only in states before their creation/event; they cannot be supplied by clients to fabricate state. Cancelled accepted loans can lack USDC/receipt accounts; cleanup only includes accounts actually created, validated through flags/Options and derivations. Open drafts have no Loan; close only the cancelled request. An accepted request is closed only with its resolved associated Loan. Market/oracle and venue/reserves remain alive for their own profile lifetime.

Maximum allocation summary (Borsh Options allocate their maximum tagged payload):

| Record / value | Maximum Borsh data bytes | Allocated account bytes |
| :---- | :---- | :---- |
| TermsV1 | 53 | Nested value; no standalone account |
| InitLimitsV1 | 44 | Nested value; no standalone account |
| Market | 491 | 499 (8-byte discriminator included) |
| TestOracle | 123 | 131 (8-byte discriminator included) |
| LoanRequest | 166 | 174 (8-byte discriminator included) |
| Loan | 521 | 529 (8-byte discriminator included) |
| TestVenue | 309 | 317 (8-byte discriminator included) |
| Classic SPL USDC vault / reserve | Token-program layout | 165 |
| Classic SPL receipt mint | Token-program layout | 82 |
| Token-2022 collateral vault / reserve | Base account plus ImmutableOwner TLV | 170 |

## Acceptance coverage and implementation status

The requirement table's acceptance cases are mandatory future tests, not claims that tests already exist. Test-first implementation must name tests after the requirement IDs, observe behavioral failures first, and add sequence fuzz coverage for every Rule being implemented. In particular:

- Quote/fee/valuation rounding at every stage; zero and all numeric boundaries; over-cap principal rejection; exact TermsV1 mismatch; fee changes after acceptance; current LTV/buffer funding changes; funded drawdown without LTV repricing.
- Publisher/owner/feed substitution; positive/max price and confidence bounds; age 299/300/301; future publication fixtures; failed updates preserve prior observation; recovery actions independent of feed outage.
- All signer/PDA/cross-loan/mint/program/ATA substitutions; wrong expected counter and counter overflow; no ID reuse; canonical bumps and layout/version checks.
- Receipt one-token issuance/revocation and no remint; original-lender claims despite transfer/burn; unilateral refund with missing recipient ATAs and correct rent payer separation.
- Actual venue CPI, zero output, insufficient reserves, below oracle floor, caller-supplied lower/higher minimum, malicious reserve/output account substitution; failed sale retains collateral/state and is retryable.
- Donations before/after each action never enlarge collateral value or entitlements; sale balance delta excludes prior USDC; recorded Q only is sold; terminal residuals go to borrower; outstanding claims block cleanup; failed sweep/ATA creation rolls back closure.
- Changed mint issuer/profile blocks new exposure; possible exact recovery after authority change; incompatible transfer rollback; no unsupported extension-account forwarding or admin bypass.

The existing domain module has no serialized on-chain accounts, oracle adapter or token CPIs. Its private fields and proposed transition interface need validated account adaptation when handlers are implemented. Its checked positive/representable duration check is not the market's full 60-second/7-day validation. Do not interpret existing passing tests as satisfaction of these new instruction requirements.

### Implementation and test traceability: lifecycle domain slice

The standalone [lifecycle module](../programs/collateralized-lending/src/lifecycle.rs) proposes transitions without mutating accounts or moving tokens. Its [requirement examples](../programs/collateralized-lending/tests/test_lifecycle.rs) and [sequence-fuzz tests](../programs/collateralized-lending/tests/test_lifecycle_fuzz.rs) cover the domain behavior below. This is partial requirement coverage, not completion of the corresponding on-chain instructions or financial guarantees. Request cancellation still requires the integrating handler to verify that an associated loan is unfunded; sale/claim completion flags must come from recorded entitlements, never caller assertions.

| Requirement | Example/boundary tests | Sequence fuzz test |
| :---- | :---- | :---- |
| REQ-20 | `req_20_undrawn_and_repaid_loans_cannot_default` | Default eligibility is also checked after every generated action by the REQ-36/REQ-40 sequence suite. |
| REQ-29 | `req_29_checked_timestamp_arithmetic_refuses_overflow_without_mutation` | `req_29_fuzz_failed_domain_actions_preserve_state` |
| REQ-36 | `req_36_request_transitions_are_explicit_and_terminal`; `req_36_funding_expires_at_seven_days_and_cannot_repeat` | `req_36_fuzz_only_specified_transitions_succeed` |
| REQ-37 | `req_37_only_drawdown_activates_and_sets_maturity_from_draw_time` | Activation is also checked by the REQ-36 sequence suite. |
| REQ-38 | `req_38_drawdown_and_refund_have_disjoint_deadline_boundaries` | `req_38_fuzz_drawdown_and_refund_never_overlap` |
| REQ-39 | `req_39_active_loan_cannot_return_to_origination_or_refund` | `req_39_fuzz_active_loans_never_return_to_origination` |
| REQ-40 | `req_40_repayment_includes_maturity_and_excludes_default_window` | `req_40_fuzz_repayment_and_default_are_exclusive` |
| REQ-41 | `req_41_terminal_states_do_not_reopen_and_pending_claims_can_resolve` | `req_41_fuzz_terminal_loans_never_reopen` |

Each named sequence test runs 256 reproducible seeds of 256 attempted actions, checks every scoped Rule (REQ-29, REQ-36, REQ-38 through REQ-41) after each attempt, and asserts all nine loan states and all ten action variants were exercised. Cases include successful, rejected, repeated and out-of-order actions; test snapshots are built through valid transitions. Reproduce a failure with `LENDING_FUZZ_SEED=<reported seed> cargo test -p collateralized-lending --test test_lifecycle_fuzz`. Domain values contain no token balances; token conservation, account authorization, CPI failure rollback and on-chain Clock integration still require instruction-level tests.

Test-first evidence for this slice: the requirement tests compiled against behavior-free interface scaffolding and all 15 failed because lifecycle behavior was absent; the implementation then made all 15 pass. The tests import the compiled crate and follow the reference project’s `tests/test_*.rs` plus shared `tests/common/` fixture structure. Run both targets with `cargo test -p collateralized-lending --test test_lifecycle --test test_lifecycle_fuzz`.

All other requirements remain unverified by this slice. Their absent instruction-level tests are coverage gaps, not implicit passes. The unrelated counter-scaffold test has been retired; the counter code is not an implementation of lending market initialization. Requirement-named instruction tests remain necessary when the actual lending handlers are implemented.



### Implementation and test traceability: loan origination

IX-04, IX-05 and IX-07 through IX-09 have LiteSVM instruction tests that load the built program and exercise the real token programs. Coverage in this table is scoped to these instructions.

| Instructions | Coverage | Tests |
| :---- | :---- | :---- |
| IX-04 | Request counter allocation, input bounds, valuation cap, pause and oracle validation (REQ-13, REQ-14, REQ-22, REQ-27, REQ-28, REQ-44, REQ-50, REQ-51, REQ-60) | [Request tests](../programs/collateralized-lending/tests/test_requests.rs) |
| IX-05, IX-07 | Exact terms and collateral movements, borrower authorization, request state and token profile (REQ-15, REQ-29, REQ-36, REQ-39, REQ-44 through REQ-48, REQ-52, REQ-57, REQ-59) | [Request tests](../programs/collateralized-lending/tests/test_requests.rs) and origination sequence |
| IX-08, IX-09 | Funding eligibility, receipt issuance and revocation, exact principal payout, terms preservation, state and deadline checks (REQ-14, REQ-16, REQ-17, REQ-24, REQ-27, REQ-29, REQ-36 through REQ-39, REQ-45 through REQ-48, REQ-52, REQ-56, REQ-59) | [Funding and drawdown tests](../programs/collateralized-lending/tests/test_funding.rs) and origination sequence |

The [origination sequence test](../programs/collateralized-lending/tests/test_origination_fuzz.rs) runs 24 seeds with 96 attempts each. It compares outcomes to a separate state model, checks account data and token balance rollback on rejection, and verifies that vault donations are excluded from the recorded terms and payouts. Replay with `LENDING_FUZZ_SEED=<seed> cargo test -p collateralized-lending --test test_origination_fuzz`. Each suite uses the bootstrap identity configured for its SBF build.

### Implementation and test traceability: repayment, refund and claims

| Instructions | Coverage | Tests |
| :---- | :---- | :---- |
| IX-10 | Either party can refund at the deadline, with exact principal and collateral returns to fixed recipients and ATA rent charged to the actor (REQ-25, REQ-38, REQ-39, REQ-47, REQ-48, REQ-57) | [Recovery tests](../programs/collateralized-lending/tests/test_recovery.rs) and recovery sequence |
| IX-11, IX-12 | Exact stored debt and fee, inclusive maturity, atomic collateral release and an original-lender claim independent of the receipt (REQ-18, REQ-19, REQ-21, REQ-40, REQ-43, REQ-49, REQ-51) | [Recovery tests](../programs/collateralized-lending/tests/test_recovery.rs) and recovery sequence |
| IX-14, IX-15 | Fixed recipient payouts in either order without expiry, replay rejection and transition to Settled after both claims (REQ-26, REQ-31, REQ-36, REQ-41) | [Recovery tests](../programs/collateralized-lending/tests/test_recovery.rs) and recovery sequence |

The [recovery sequence](../programs/collateralized-lending/tests/test_recovery_fuzz.rs) runs 24 seeds with 96 attempts per starting state (Funded, Active and Liquidated). It checks state and exact token balances after every attempt, including rejects caused by substituted accounts, and exercises recovery with a stale feed and a changed collateral issuer profile (REQ-27, REQ-29, REQ-44 through REQ-47, REQ-59). Liquidated accounts are seeded with post-sale allocations for the claim tests. Replay with `LENDING_FUZZ_SEED=<seed> cargo test -p collateralized-lending --test test_recovery_fuzz`.

### Implementation and test traceability: default and terminal cleanup

| Instructions | Coverage | Tests |
| :---- | :---- | :---- |
| IX-16 | Permissionless marking after strict maturity, independent of the oracle and token accounts (REQ-20, REQ-29, REQ-36, REQ-40) | [Default tests](../programs/collateralized-lending/tests/test_default.rs) and default sequence |
| IX-13 | Pinned two-program CPI, age and proceeds floor boundaries, rollback and retry, exact sale deltas, waterfall and losses, independent claims (REQ-27, REQ-29 through REQ-31, REQ-43, REQ-45, REQ-46, REQ-49, REQ-51, REQ-54, REQ-55, REQ-57, REQ-59, REQ-63) | [Default tests](../programs/collateralized-lending/tests/test_default.rs), [Token-2022 profile tests](../programs/test-swap/tests/test_token_profile.rs) and default sequence |
| IX-17 | Pending-claim rejection, canonical gift destinations, omitted unfunded vaults, atomic rollback, recorded rent payers and preserved request sequence (REQ-29, REQ-36, REQ-41, REQ-42, REQ-45 through REQ-48, REQ-57 through REQ-60) | [Default tests](../programs/collateralized-lending/tests/test_default.rs) and default sequence |

The [default sequence](../programs/collateralized-lending/tests/test_default_fuzz.rs) runs 24 seeds with 96 attempts each against both built programs. It compares default, sale, repayment, claims and cleanup against a separate state and balance model after every attempt. Rejections also compare account snapshots. Replay with `LENDING_FUZZ_SEED=<seed> cargo test -p collateralized-lending --test test_default_fuzz`.

## Decisions and remaining work

Policy and derivation/layout decisions for this devnet profile are resolved. Remaining work is implementation, requirement-named tests/fuzzing, deployment manifest/key/mint generation, deployment, reserve funding and end-to-end testing. Actual-SPCX/production-oracle/Jupiter compatibility remains outside this milestone.

The domain glossary is [GLOSSARY.md](../GLOSSARY.md). Trade-offs are recorded in [pause behavior](../docs/adr/0001-preserve-funded-drawdown-during-pause.md), [lender entitlement](../docs/adr/0002-bind-entitlement-to-original-lender.md), [custody](../docs/adr/0003-isolate-loan-custody-and-pin-payouts.md), [bootstrap](../docs/adr/0004-authorize-market-bootstrap.md), [receipts](../docs/adr/0005-issue-one-informational-receipt-per-loan.md), [asset identities](../docs/adr/0006-pin-market-assets-and-treasury.md), [token programs](../docs/adr/0007-use-token-2022-collateral-and-classic-payment-tokens.md), [controlled devnet integrations](../docs/adr/0008-use-controlled-devnet-assets-and-integrations.md), [financial rules](../docs/adr/0009-use-whole-term-rates-and-a-single-ltv.md), [quote binding](../docs/adr/0010-bind-quotes-and-check-ltv-before-funding.md), [nonreused identities](../docs/adr/0011-use-versioned-markets-and-nonreused-request-identities.md), and [unexpected assets](../docs/adr/0012-return-unexpected-vault-assets-to-borrower.md).
