# **Program Specification: RWA Collateralized Lending Protocol**

### Overview

A decentralised, fixed-term lending protocol on Solana that allows users to borrow USDC against tokenized RWAs. Lenders are matched with borrowers that match their risk profile and lend directly to them

### Scope

In Scope:

- A single collateral asset (SPCX) and USDC as the lending asset  
- Fixed duration loans with pre-determined protocol fees and variable interest depending on borrower suggestions and lenders risk appetite  
- Borrowers send loan requests as the start of the process, providing ready offers that lenders can evaluate  
- The program evaluates the collateral (price and liquidity) and provides loan terms to the borrower which they choose to accept or not  
- Borrowers deposit the collateral and wait for matching with a lender willing to accept the risk  
- Loans are funded by individual lenders and they are issued a receipt token  
- On loan repayment, the collateral is released to the borrower and the lender is refunded the loan amount and the pre-agreed interest  
- On borrower default, collateral is sold on the market enabling the lenders to recover their funds  
- Deployment and testing on Solana devnet

Out of Scope:

- On default, the protocol sells the collateral. No option for the lender to take the collateral instead, ensuring they get the same asset they deposited  
- No common liquidity pool for lenders or borrowers. Loans are evaluated on a case by case basis by individual lenders  
- Long loan terms are not supported \- all loans have a specified duration  
- No price-triggered liquidations before maturity of the loans. The lenders assume the risk of collateral falling in value  
- The protocol does not take the risk of the loans. The lenders take the risk and they are compensated for the risk by the interest rate charged on the loan  
- A secondary market trading feature for receipt tokens; ordinary token transfers remain allowed and convey no financial rights  
- Multiple collateral assets. To prove the idea, we will focus only on SPCX as the collateral asset

### Actors

#### **Direct actors (sign transactions)**

* **Borrower.** They deposit SPCX as collateral, borrow USDC, and repay when the loan is due.   
* **USDC lender.** They evaluate the available loan offers and lend USDC to a specific borrower with the most appropriate borrowing terms for their risk appetite  
* **Oracle publishers.** The data providers who sign and push the SPCX price. They don’t use the lending market, but they feed it.

#### **Beneficiaries (get value without signing)**

* **Depositor’s counterparties.** If the borrower spends the USDC elsewhere, those recipients benefit indirectly.  
* **Jupiter Markets.** They provide a decentralized trading venue for the SPCX token on chain, and is the venue for the collateral liquidation on completion of the loan term. The liquidity depth affects the realization of the collateral value  
* **Backpack Securities.** The authority and issuer of SPCX token on Solana

#### **Stakeholders (interested, but not in the transaction path)**

* **Backpack Securities as custodian and regulated broker.** Its legal and custody structure backs the redemption promise behind the SPCX token  
* **SpaceX as the underlying company.** Its corporate actions affect the asset.  
* **Competing RWA-related lending products.** There are other tokenized RWA products with different economic structures. They compete for the same users and affect SPCX liquidity.  
* **Oracle provider.** Its reputation is on the line if its feed fails during a liquidation.  
* **Solana validators and the network.** Congestion can delay liquidations at the worst moment.  
* **Regulators.** Market regulators shape the trading hours  
* **Nasdaq**. The primary venue for trading the SPCX stock. Its trading hours set the time span when price discovery and exits stop.

### Use cases

| ID | Name | Actor | What changes |
| :---- | :---- | :---- | :---- |
| UC-01 | Request loan | Borrower | Specify the collateral quantity, requested amount and loan duration. |
| UC-02 | Review loan quote | Borrower | Review the eligible loan amount, interest rate, fees, repayment amount and duration |
| UC-03 | Accept loan offer | Borrower | Accept the loan terms and deposit collateral into the on-chain escrow |
| UC-04 | Cancel unfunded loan | Borrower | Cancel an unfunded loan request and recover the deposited collateral |
| UC-05 | Fund loan | Lender | Select and accept a loan offer, transfer USDC to the on-chain escrow and receive a receipt token |
| UC-06 | Draw down loan | Borrower | Transfer the USDC from the on-chain escrow to their wallet |
| UC-07 | Repay loan | Borrower | Repay the full fixed principal, interest and fee while Active and at or before maturity; recover collateral and enter Repaid. |
| UC-08 | Claim Repayment | Original lender | Sign to claim recorded principal and interest once; receipt possession or burning is not required. |
| UC-09 | Liquidate collateral on unpaid loan | Anyone marks default; lender executes sale | Mark overdue Active loan Defaulted; sell collateral into configured USDC and enter Liquidated. |
| UC-10 | Claim Defaulted Loan | Original lender | Sign to claim positive recorded recovery independently of borrower surplus; zero recovery is resolved automatically at liquidation. |
| UC-11 | Configure Protocol | Protocol Operator | Initialise supported assets, maximum allowed Loan To Value (LTV), protocol fees |
| UC-12 | Assess Collateral | Protocol Operator | Fetch oracle prices, assess collateral value and calculate the maximum eligible loan amount |
| UC-13 | Refresh Collateral Prices | Protocol Operator | Refresh oracle prices to ensure valid loan quotes |
| UC-14 | Refund Undrawn Loan | Borrower / Original lender | Either party signs alone after the deadline; principal returns to original lender and collateral to borrower, atomically extinguishing the financial entitlement. |
| UC-15 | Claim Surplus | Borrower | Claim recorded liquidation surplus once, with no expiry and independently of lender recovery. |
| UC-16 | Close resolved accounts | Anyone | Close eligible accounts and empty vaults; return rent to recorded account payers. |

### Requirements

| ID | Requirement | Traces to | Test |
| :---- | :---- | :---- | :---- |
| REQ-13 Behaviour | When a borrower submits a loan request, the program shall value the collateral using an oracle price and available liquidity (quantity \* oracle price \* (1- volatility\_buffer) | UC-01, UC-02, UC-12 | Given a loan request with a collateral of 100 SPCX and an oracle price of \$125 and a volatility buffer of 10%, the collateral shall be valued at \$11,250 |
| REQ-14 Behaviour | When the program evaluates the loan request, it shall limit the quote to the maximum LTV configured | UC-01, UC-02, UC-12 | Given a collateral of 100 SPCX and an oracle price of \$125 and a volatility buffer of 10% and a max LTV of 50% the program shall generate a loan quote of \$5,625 |
| REQ-15 Access | The program shall only allow the original borrower to cancel and redeem the collateral for an unfunded loan | UC-04 | Given Borrower A with a deposited collateral of 100 SPCX, when Borrower B tries to redeem the collateral, the request is refused and no collateral moves |
| REQ-16 Refusal | The program shall only allow drawing down on loans with the collateral secured | UC-06 | Given no collateral is deposited, the program shall not allow drawing down  |
| REQ-17 Behaviour | Successful funding records the original lender immutably and issues its informational receipt token. | UC-05 | Funding and receipt issuance succeed atomically. Receipt transfers do not change the recorded lender or any financial entitlement. |
| REQ-18 Behaviour | When a borrower repays a loan, the program shall split the proceeds to the principal amount, interest, protocol fee and release the collateral | UC-07 | Given the borrower repays the loan, the funds shall be used to repay the principal, interest and fees then release the collateral to the borrower |
| REQ-19 Access | Only the recorded original lender may sign to claim an unclaimed repayment entitlement. Payment and consumption of the entitlement are atomic; receipt possession and burning are not required. | UC-08 | Wrong signer fails with Unauthorized even if holding the receipt; original lender can claim without it; repeat claim fails. |
| REQ-20 Behaviour | Anyone may mark an unpaid Active loan Defaulted only when on-chain Unix time is strictly greater than maturity. | UC-09 | At maturity default fails; one second after it succeeds; failed marking moves no assets; Repaid loans cannot default. |
| REQ-21 Behaviour | Successful repayment transitions Active to Repaid atomically, releases collateral, and preserves the account for lender claims. Account closure is a separate action. | UC-07, UC-08, UC-16 | Repaid rejects further repayment, drawdown and default; claim_repay remains available. |
| REQ-22 Behaviour | The program shall only allow accepting loan requests when configured by an admin with the program parameters  | UC-11 | When the program is configured with the Max LTV, volatility buffer, oracle feed and accepted collateral, fee, then it can allow loan requests |
| REQ-23 Access | The program shall only allow the admin to update market parameters | UC-11 | When the program is already initialized, it shall only allow the admin to update the market params \- oracle feed, Max LTV params, fee, volatility buffer |
| REQ-24 Access | The program shall only allow the borrower who has deposited the collateral to draw down the loan | UC-06 | When the request is valid and the oracle is not stale and the loan is funded, the program shall allow the borrower to draw down the loan |
| REQ-25 Behaviour | At or after the 24-hour drawdown deadline, borrower or original lender may independently refund an undrawn Funded loan: principal to original lender, collateral to borrower, entitlement extinguished, state Refunded. | UC-14 | Either party succeeds without the other signing or presenting a receipt; before deadline fails; repeat refund fails. No interest or fee is charged. |
| REQ-26 Behaviour | In Liquidated, borrower may claim recorded surplus once, with no expiry and in either claim order. | UC-15 | Lender claiming first cannot block surplus. Zero surplus is resolved automatically. Last resolved obligation permits Settled. |
| REQ-27 Rule | The program shall only allow loan quoting when the oracle is available and healthy | UC-01, UC-02, UC-03, UC-05, UC-06, UC-12, UC-13 | Given the oracle is unavailable or stale, the program shall not generate an invalid loan quote, allow funding or drawdown of loans |
| REQ-28 Rule | Initialization and parameter updates shall reject invalid or incomplete configuration using the validation contract below. | UC-11 | Boundary values pass only within specified bounds; invalid input leaves configuration unchanged. |
| REQ-29 Rule | Every instruction shall validate its authorization, accounts, inputs, and allowed state; unsuccessful instructions shall leave program state and token balances unchanged. Consumed claims and completed transitions cannot execute twice. | UC-01 through UC-16, where applicable | Wrong signer/account/mint, invalid state, arithmetic failure, insufficient funds, or failed CPI rejects atomically. Repeated successful transfers or claims cannot pay twice. |
| REQ-30 Behaviour | Sale from Defaulted records actual USDC proceeds and allocates lender principal, lender interest, protocol fee, then borrower surplus; successful sale enters Liquidated. | UC-09 | Failed swap or proceeds below min_proceeds leaves Defaulted and assets unchanged. Successful sale cannot repeat; allocations sum to actual proceeds. |
| REQ-31 Access | In Liquidated, only the original lender may sign to claim positive recorded recovery once, independently of borrower surplus and with no expiry. Zero recovery is resolved automatically during liquidation. | UC-10 | Transferred receipt grants no claim; destroyed receipt cannot block payment. Zero recovery needs neither signature nor burn. Last resolved obligation permits Settled. |
| REQ-36 Rule | Every state-changing instruction validates current request/loan state against the transition table. | UC-01 through UC-16 | Any request/loan lifecycle transition absent from the table fails atomically with InvalidState. Market configuration and oracle updates follow their own validation contracts. |
| REQ-37 Behaviour | Successful drawdown alone activates a Funded loan and sets maturity to drawn_at + duration_seconds. | UC-06 | Failed USDC transfer leaves Funded and maturity unset; successful drawdown enters Active. |
| REQ-38 Rule | Drawdown occurs at most once, strictly before its deadline. | UC-06, UC-14 | Before deadline succeeds once; at or after deadline fails; refund is eligible at equality. |
| REQ-39 Rule | Active loans never return to origination states or enter Cancelled/Refunded. | UC-06, UC-07, UC-09 | Attempts to fund, cancel, or refund an Active loan fail. |
| REQ-40 Rule | Repayment and default settlement are mutually exclusive. Repayment requires Active and now <= maturity; default marking requires Active and now > maturity; sale requires Defaulted. | UC-07, UC-09 | At maturity only repayment is eligible; after maturity repayment fails even before mark_default executes. |
| REQ-41 Rule | Cancelled, Refunded and Settled records cannot reopen. Claims in Repaid/Liquidated do not resume borrowing. | UC-04, UC-08, UC-10, UC-14, UC-15 | Repeated terminal transitions fail; independent outstanding claims remain executable. |
| REQ-42 Rule | Close accounts only after financial entitlements, fees, collateral and vault assets are resolved; empty vaults before closing; return rent to recorded payer of each account. Receipt possession, supply or burning cannot block closure. | UC-16 | Outstanding entitlement or vault asset blocks closure. Surviving informational receipts do not. Caller cannot redirect rent or assets. |

| REQ-43 Rule | Receipts are transferable informational tokens, not bearer claims; transfer or destruction cannot change entitlement, refund eligibility or account closure. | UC-05, UC-08, UC-10, UC-14, UC-16 | A recipient of a transferred receipt cannot claim; the original lender remains eligible without a receipt. No secondary trading feature is provided. |

#### Validation and failure contract

REQ-28 and REQ-29 apply alongside each instruction's listed requirements. Validate signer identity, account ownership and association, PDA authority, token mint and destination, state, and input bounds. All arithmetic must be checked; arithmetic failure returns `ArithmeticError`. Invalid account relationships return `InvalidAccount`; incorrect mints return `InvalidMint`. Missing or internally inconsistent required configuration returns `InvalidConfiguration`. The per-handler error lists below are supplemented by these common errors and by the applicable validation rows. Propagate token/swap CPI failures atomically, including insufficient balance, frozen accounts, and failed transfers. Transaction fees are outside the unchanged-token-balance guarantee.

The rules below distinguish specified bounds from policy decisions still needed. A pending policy is an implementation blocker for the affected instruction; it is not permission to choose a default silently.

| ID | Validation / failure case | Rule and acceptance criteria | Instructions / requirements |
| :---- | :---- | :---- | :---- |
| V-01 | Market configuration | LTV, fee, and volatility buffer are expressed in bps and must be within 0–10,000 inclusive; values above 10,000 fail with `InvalidParams`. Required mints/feed must identify the supported assets and provider. Reject duplicate initialization. **Pending:** stricter business bounds, scalar max LTV versus `ltv_tiers`, and configuration fields/arguments for the remaining limits. | IX-01, IX-02; REQ-22, REQ-28 |
| V-02 | Amounts and arithmetic | Zero collateral or principal fails with `InvalidAmount`; principal above the configured cap or calculated LTV cap fails with `LtvExceeded`. Check decimal conversion, multiplication, division, and sums for overflow. **Pending:** rounding direction and supported decimal ranges. | IX-04, IX-05, IX-08; REQ-13, REQ-14, REQ-29 |
| V-03 | Duration and interest | Duration is positive and in seconds, within configured inclusive bounds. Full fixed-term interest and fee apply even to early repayment. **Pending:** duration limits, rate basis and limits, origination rate argument, and rounding. | IX-04, IX-05, IX-08; REQ-29 |
| V-04 | Expiry and drawdown | Accepted offer expires 604,800 seconds after acceptance; funding requires now < funding_deadline. Drawdown requires Funded and now < funded_at + 86,400. Refund requires Funded and now >= draw_deadline. Check one second before, at and after deadlines. | IX-05, IX-08, IX-09, IX-10; REQ-24, REQ-25, REQ-38 |
| V-05 | Oracle health | Reject missing data with `OracleUnavailable`, invalid feed/price/encoding with `OracleInvalid`, and data older than the permitted age with `OracleStale`. Do not trust cached Fresh status without checking observation age. **Pending:** provider verification, maximum age, confidence threshold, decimals, future-time tolerance, and whether a failed refresh records health or simply rejects. Check exact freshness boundary as well as either side. | IX-04, IX-05, IX-06, IX-08, IX-09; REQ-27 |
| V-06 | Pause | Pause blocks IX-04, IX-05 and IX-08 only. Drawdown, cancellation, refund, repayment, refresh, default, claims and cleanup remain available subject to their own guards. Uninitialized market fails operational instructions. | IX-01 through IX-17; REQ-22, REQ-23, REQ-29 |
| V-07 | Repayment | Require Active and now <= maturity; transfer exactly principal + fixed interest + fee; no partial repayment or excess debit. Before/on maturity allowed; after maturity returns RepaymentExpired. Full payment and collateral release are atomic. Enter Repaid and retain claim records. | IX-11, IX-12; REQ-18, REQ-21, REQ-40 |
| V-08 | Default and sale | Permissionless mark_default requires Active and now > maturity. Lender sale requires Defaulted; sale failure preserves Defaulted. Default marking never transfers assets. **Pending:** permitted swap route, enforced slippage/minimum-proceeds policy and liquidation oracle policy. | IX-13, IX-16; REQ-20, REQ-30, REQ-40 |
| V-09 | Claims and refunds | Repayment requires Repaid and original-lender signature; positive recovery requires Liquidated and original-lender signature; surplus requires recorded borrower signature. Enforce independent resolution flags with no expiry. Zero recovery/surplus resolves automatically during liquidation. Expired undrawn refund requires either borrower or original lender, never both. No financial operation requires receipt possession or burn. | IX-10, IX-12, IX-14, IX-15; REQ-19, REQ-25, REQ-26, REQ-31, REQ-43 |
| V-10 | Terms and custody | Funding/drawdown must reject differing expected terms with `TermsMismatch`; drawdown with absent/insufficient escrowed collateral fails with `CollateralNotSecured`. Validate vault/mint/authority and recorded recipient on every asset movement. **Pending:** terms snapshot/version encoding and detailed custody account design. Accepted principal, collateral, fixed interest, fee and duration cannot be changed by later market updates. | IX-05, IX-07 through IX-15; REQ-16, REQ-24, REQ-29 |

REQ-27 maps to quoting, funding, and drawdown as stated in its acceptance criterion. Its original UC-09 reference did not specify a liquidation oracle rule; that decision is tracked in V-08.

UC-02 is an off-chain review of the quote and loan terms; it has no separate transaction handler. The mappings below identify the handlers supplying and validating that information. Existing account and CPI lists remain incomplete and must be reconciled in the lifecycle/custody work before implementation.

### State machine and devnet defaults

REQ-36 through REQ-42 govern all lifecycle handlers below in addition to their listed requirements.

All time guards use `Clock.unix_timestamp` in seconds. Use checked timestamp addition; timestamps are chain time, not a client-provided clock. Accepted principal, collateral, fixed interest, fee and duration are immutable and stored on the loan with its deadlines. The initial version uses a fixed 604,800-second funding window and an 86,400-second drawdown window; admin changes cannot alter existing loan deadlines. Open requests are drafts without an automatic time expiry; the borrower may cancel them. Acceptance atomically marks the request Accepted, creates its one associated Loan in Accepted, and escrows collateral. An accepted request is consumed and cannot create another loan.

| Current lifecycle state / record | Instruction | Guard and atomic result |
| :---- | :---- | :---- |
| No request | create_request | Create Open request. |
| Open request | accept_and_deposit | Borrower accepts terms and secures collateral; create Accepted loan; funding_deadline = now + 604,800. |
| Open request | close_request | Borrower cancels draft; no collateral transfer required. |
| Accepted loan | close_request | Borrower cancels unfunded offer at any time, including after funding expiry; return collateral and mark associated request/loan Cancelled. |
| Accepted loan | fund_loan | now < funding_deadline; transfer principal and issue receipt; enter Funded and set funded_at = now, draw_deadline = now + 86,400. |
| Funded | draw_down | now < draw_deadline; transfer principal; set drawn_at = now and maturity = now + duration_seconds; enter Active. |
| Funded | refund_expired | now >= draw_deadline; either borrower or original lender signs alone; return principal to original lender and collateral to borrower; extinguish entitlement atomically; enter Refunded. |
| Active | repay | now <= maturity; transfer full fixed repayment, pay protocol fee and return collateral; enter Repaid. |
| Active | mark_default | now > maturity; permissionless state update to Defaulted; no token transfer. |
| Defaulted | settle_default | Original lender executes validated full collateral sale; record proceeds and losses, allocate entitlements, resolve zero entitlements and pay allocated fee atomically. Enter Liquidated if claims remain, otherwise Settled. Failed sale stays Defaulted. |
| Repaid | claim_repay | Original lender signs; pay its recorded entitlement and consume it atomically; enter Settled when all obligations resolved. No receipt needed. |
| Liquidated | claim_proceeds / claim_surplus | Resolve caller's entitlement once; remain Liquidated until lender, borrower and fee obligations are resolved, then enter Settled. Either claim order works. |
| Cancelled / Refunded / Settled | close_resolved | Permissionless closure only after all entitlements and assets are resolved; close empty vaults and records, refund rent to each recorded payer. An Accepted request may close together with its terminal associated loan; it cannot close independently while that loan is live. |

Cancelled, Refunded and Settled cannot reopen. Claims never expire. The original lender is the immutable funding signer recorded on the loan; receipt transfers or destruction never change the creditor. Only that lender signs positive lender claims; destinations must be USDC accounts owned by that lender. Borrower claims require the recorded borrower. Each payment atomically marks its entitlement resolved, independently of the other party. Surviving receipts convey no financial rights, including after loan closure, and cannot authorize creation or reopening of any obligation.

Zero lender recovery and zero borrower surplus are marked resolved automatically during liquidation without signatures or transfers. Receipt possession and burning are never financial preconditions; optional holder-authorized burning is independent token cleanup and cannot be required by a claim, refund or closure transaction. Lost receipts cannot lock funds. Inaccessible wallets with positive entitlements still keep accounts open; no administrative claim recovery, confiscation or expiry is provided.

On repayment, set lender_entitlement = principal + interest, lender_resolved = false and surplus = 0 with surplus_resolved = true; fee and collateral disposition complete in the repayment transaction. On undrawn refund, mark financial entitlements resolved only after returning both assets; receipt state is irrelevant. On liquidation, set each resolution flag from its allocated entitlement (zero means resolved); successful claims atomically consume their recorded entitlement using the corresponding flag.

For sale proceeds S, allocate sequentially: principal_paid = min(S, principal); interest_paid = min(S − principal_paid, interest); fee_paid = min(S − principal_paid − interest_paid, fee); surplus = S − principal_paid − interest_paid − fee_paid. Store lender recovery as principal_paid + interest_paid. Record principal_loss = principal − principal_paid and interest_loss = interest − interest_paid. Unrecovered debt is lender loss, not an outstanding claim against protocol funds. If all entitlements are zero/resolved and fee/collateral disposition is complete, enter Settled in the same sale transaction without a separate empty-claim call. No additional interest or late fee accrues. Pay fee_paid to treasury in the sale transaction; failed treasury transfer rolls the sale back.

Settled describes financial completion, not account deletion. Account cleanup requires zero vault balances, resolved collateral, paid fees and resolved lender/borrower entitlements; receipt supply and receipt token accounts are excluded from loan closure conditions. Unexpected vault deposits block closure until their disposition is specified; cleanup cannot redirect them. Loan/request identifiers must not be reused to reopen a closed obligation. Account rent payer is recorded per created account, including vaults.

The confirmed pause and maturity boundaries retain the approved defaults: funded drawdown remains available during a pause subject to oracle, collateral and deadline checks; repayment is allowed at maturity and default only afterward. See [the glossary](../GLOSSARY.md), [funded drawdown ADR](../docs/adr/0001-preserve-funded-drawdown-during-pause.md), and [original lender entitlement ADR](../docs/adr/0002-bind-entitlement-to-original-lender.md).

### Architecture

**IX-01 · init\_market**

* **ID and handler:** IX-01, init\_market(). Arguments: max\_ltv, fee\_bps, feed\_id, volatility\_buffer\_bps, paused  
* **Implements:** REQ-22, REQ-28  
* **Use cases:** UC-11
* **Signer:** Program Admin  
* **Accounts:** admin (signer, mutable); market (PDA seeds \["market", usdc\_mint\], mutable); usdc\_mint, spcx\_mint, system\_program  
* **CPIs:** None  
* **Errors:** InvalidParams, InvalidConfiguration, MarketAlreadyInitialized
* **Off-chain:** App indexes the oracle for previews of loan quotes

**IX-02 · set\_market\_params**

* **ID and handler:** IX-02, set\_market\_params(). Arguments: max\_ltv, fee\_bps, feed\_id, volatility\_buffer\_bps, paused  
* **Implements:** REQ-23, REQ-28  
* **Use cases:** UC-11
* **Signer:** Program Admin  
* **Accounts:** admin (signer, mutable); market (mutable)  
* **CPIs:** None  
* **Errors:** Unauthorized, InvalidParams, InvalidConfiguration
* **Off-chain:** App indexes the oracle for generating loan quotes and valuing collateral

**IX-03 · set\_paused**

* **ID and handler:** IX-03, set\_paused(). Arguments: paused: bool  
* **Implements:** REQ-23  
* **Use cases:** UC-11
* **Signer:** Program Admin  
* **Accounts:** admin (signer, mutable); market (mutable)  
* **CPIs:** None  
* **Errors:** Unauthorized. Repeating the current pause value succeeds without changing it.
* **Off-chain:** UI shows market as available / unavailable

**IX-04 · create\_request**

* **ID and handler:** IX-04, create\_request(). Arguments: collateral\_units: u64, loan\_amount: u64, duration_seconds: u64  
* **Implements:** REQ-13, REQ-14, REQ-22, REQ-27, REQ-29  
* **Use cases:** UC-01, UC-02, UC-12
* **Signer:** borrower  
* **Accounts:** borrower (signer); request PDA (seeds \[b"request", market, borrower, request\_id\], mutable), market  
* **CPIs:** None  
* **Errors:** InvalidAmount, InvalidDuration, InvalidInterestRate, InvalidConfiguration, LtvExceeded, MarketUnavailable, OracleUnavailable, OracleInvalid, OracleStale
* **Off-chain:** UI is updated to list the open requests

**IX-05 · accept\_and\_deposit**

* **ID and handler:** IX-05, accept\_and\_deposit(). Arguments: max\_loan: u64  
* **Implements:** REQ-13, REQ-14, REQ-27, REQ-29  
* **Use cases:** UC-03, UC-12
* **Transition:** Open request → Accepted loan; atomic collateral deposit and terms acceptance.
* **Signer:** borrower  
* **Accounts:** borrower (signer); request PDA (seeds \[b"request", market, borrower, request\_id\], mutable), market  
* **CPIs:** transfer_checked (borrower collateral account → loan collateral vault). Accounts additionally require associated loan/request, borrower collateral account, vault, collateral mint, vault PDA authority, token and system programs.  
* **Errors:** Unauthorized, InvalidState, RequestExpired, InvalidAmount, LtvExceeded, MarketUnavailable, OracleUnavailable, OracleInvalid, OracleStale; token CPI errors
* **Off-chain:** UI shows computed terms for borrower confirmation before signing.

**IX-06 · refresh\_oracle**

* **ID and handler:** IX-06, refresh\_oracle(). Arguments: none  
* **Implements:** REQ-27  
* **Use cases:** UC-13
* **Signer:** anyone  
* **Accounts:** market (mutable); spcx\_mint  
* **CPIs:** None  
* **Errors:** OracleUnavailable, OracleInvalid, OracleStale, InvalidConfiguration
* **Off-chain:** Raise health alert on invalid response

**IX-07 · close\_request**

* **ID and handler:** IX-07, close\_request(). Arguments: none  
* **Implements:** REQ-15  
* **Use cases:** UC-04
* **Transition:** Open → Cancelled, or Accepted loan → Cancelled with collateral return; never funded loans.
* **Signer:** borrower  
* **Accounts:** borrower (mutable); spcx\_mint  
* **CPIs:** For accepted loan, transfer_checked (collateral vault → recorded borrower). Include associated request/loan, collateral vault, borrower collateral account, mint, PDA authority and token program. Draft cancellation has no token CPI.  
* **Errors:** Unauthorized, InvalidState (funded or already cancelled); token CPI errors
* **Off-chain:** UI removes the loan request from open requests

**IX-08 · fund\_loan**

* **ID and handler:** IX-08, fund\_loan(). Arguments: expected\_collateral: u64, expected_duration_seconds: u64, expected\_fee: u64  
* **Implements:** REQ-17, REQ-27, REQ-29  
* **Use cases:** UC-05
* **Transition:** Accepted → Funded; funding_deadline guard; sets funded_at and draw_deadline.
* **Signer:** lender  
* **Accounts:** lender (signer), loan (mutable), lender USDC account, loan USDC vault, USDC mint, receipt mint and lender receipt account, receipt mint PDA authority, token and system programs. Receipt issuance constraints remain part of the detailed custody design.
* **CPIs:** transfer_checked (funding lender → loan USDC vault) and receipt minting to the funding lender, atomically. Record original_lender from the funding signer; receipt token ownership never updates it.
* **Errors:** InvalidState, RequestExpired, TermsMismatch, MarketUnavailable, OracleUnavailable, OracleInvalid, OracleStale; token CPI errors
* **Off-chain:** UI shows loan funded, notification sent to borrower

**IX-09 · draw\_down**

* **ID and handler:** IX-09, draw\_down(). Arguments: expected\_collateral: u64, expected_duration_seconds: u64, expected\_fee: u64  
* **Implements:** REQ-16, REQ-24, REQ-27, REQ-29  
* **Use cases:** UC-06
* **Transition:** Funded → Active; sets drawn_at and maturity only after successful drawdown.
* **Signer:** borrower  
* **Accounts:** borrower, loan(mutable), usdc\_vault(mutable), borrower\_usdc\_ata(mutable), system\_program  
* **CPIs:** transfer\_checked (vault \-\> borrower)  
* **Errors:** Unauthorized, InvalidState (including already drawn), CollateralNotSecured, DrawdownExpired, TermsMismatch, OracleUnavailable, OracleInvalid, OracleStale; token CPI errors
* **Off-chain:** UI shows loan as drawn

**IX-10 · refund\_expired**

* **ID and handler:** IX-10, refund\_expired(). Arguments: none  
* **Implements:** REQ-25, REQ-29  
* **Use cases:** UC-14
* **Transition:** Funded → Refunded; return collateral/principal and extinguish recorded entitlement atomically.
* **Signer:** Either recorded borrower or original lender; no co-signature required.
* **Receipt policy:** No receipt account, holder signature or burn is required; surviving receipt has no financial rights.
* **Accounts:** caller (signer), loan (mutable), loan USDC/collateral vaults, USDC/collateral mints, original lender USDC account, borrower collateral account, PDA authority and token program. Verify both destinations against recorded parties.
* **CPIs:** transfer_checked (collateral vault → borrower, USDC vault → original lender); rent returned only by IX-17. No receipt CPI.
* **Errors:** Unauthorized, InvalidState (drawn or already refunded), DrawdownWindowOpen; token CPI errors
* **Off-chain:** UI shows loan refunded and collateral returned

**IX-11 · repay**

* **ID and handler:** IX-11, repay(). Arguments: none  
* **Implements:** REQ-18, REQ-21, REQ-29  
* **Use cases:** UC-07
* **Transition:** Active → Repaid at or before maturity; full fixed repayment only.
* **Signer:** borrower  
* **Accounts:** borrower, loan(mutable), usdc\_vault(mutable), borrower\_usdc\_ata(mutable), treasury\_ata(mutable),collateral\_vault(mutable), borrower\_collateral\_ata(mutable)  
* **CPIs:** transfer_checked (borrower → USDC vault for principal + interest; borrower → treasury for fee; collateral vault → borrower). All succeed atomically.
* **Errors:** Unauthorized, InvalidState (including already repaid), InvalidRepaymentAmount, RepaymentExpired; token CPI errors
* **Off-chain:** UI shows exact repay amount including fees and interest

**IX-12 · claim\_repay**

* **ID and handler:** IX-12, claim\_repay(). Arguments: none  
* **Implements:** REQ-19, REQ-29  
* **Use cases:** UC-08
* **Transition:** Repaid → Settled after payment consumes the lender entitlement and all obligations are resolved.
* **Signer:** Recorded original lender.
* **Accounts:** original lender (signer), loan (mutable), loan USDC vault, original lender USDC account, USDC mint, vault PDA authority and token program. No receipt account required.
* **CPIs:** transfer_checked (loan USDC vault → original lender USDC account); atomically consume recorded entitlement. No receipt burn.
* **Errors:** Unauthorized, InvalidState, AlreadyClaimed; token CPI errors
* **Off-chain:** UI shows repayment amount including interest claimable by lender

**IX-13 · settle\_default**

* **ID and handler:** IX-13, settle\_default(). Arguments: min\_proceeds: u64  
* **Implements:** REQ-20, REQ-30, REQ-29  
* **Use cases:** UC-09
* **Transition:** Defaulted → Liquidated after successful sale/allocation; directly to Settled if all entitlements are resolved. Automatically resolve zero entitlements and record losses.
* **Signer:** Recorded original lender  
* **Accounts:** lender, loan(mutable), usdc\_vault(mutable), collateral\_vault(mutable)  
* **CPIs:** Validated swap (collateral vault → configured USDC vault), then allocated fee → treasury. Include route accounts, configured mints, PDA authority, treasury and token programs; exact route constraints remain pending in V-08.
* **Errors:** Unauthorized, InvalidState, LoanNotMatured, InsufficientProceeds; swap/token CPI errors. Liquidation oracle and swap route policy remain pending in V-08.
* **Off-chain:** UI shows settlement result

**IX-14 · claim\_proceeds**

* **ID and handler:** IX-14, claim\_proceeds(). Arguments: none  
* **Implements:** REQ-31, REQ-29  
* **Use cases:** UC-10
* **Transition:** Liquidated → Liquidated or Settled; atomically pay and resolve only the lender entitlement. Zero recovery was already resolved at sale.
* **Signer:** Recorded original lender.
* **Accounts:** original lender (signer), loan (mutable), loan USDC vault, original lender USDC account, USDC mint, vault PDA authority and token program. No receipt account required.
* **CPIs:** transfer_checked (loan USDC vault → original lender USDC account); atomically consume recorded entitlement. No receipt burn.
* **Errors:** Unauthorized, InvalidState, AlreadyClaimed; token CPI errors
* **Off-chain:** UI shows settlement result

**IX-15 · claim\_surplus**

* **ID and handler:** IX-15, claim\_surplus(). Arguments: none  
* **Implements:** REQ-26, REQ-29  
* **Use cases:** UC-15
* **Transition:** Liquidated → Liquidated or Settled; resolve borrower surplus only.
* **Signer:** borrower  
* **Accounts:** borrower, loan(mutable), usdc\_vault(mutable), borrower\_usdc\_ata(mutable)  
* **CPIs:** transfer_checked (USDC vault → recorded borrower USDC account); include USDC mint, PDA authority and token program.
* **Errors:** Unauthorized, InvalidState, NoSurplus, AlreadyClaimed; token CPI errors
* **Off-chain:** UI shows settlement result

**IX-16 · mark_default**

* **ID and handler:** IX-16, mark_default(). Arguments: none
* **Implements:** REQ-20, REQ-29, REQ-36, REQ-40
* **Use cases:** UC-09
* **Signer:** Anyone
* **Accounts:** caller (signer), loan (mutable)
* **Transition:** Active → Defaulted, only when Clock.unix_timestamp > maturity.
* **CPIs:** None; no oracle or asset movement needed.
* **Errors:** InvalidState, LoanNotMatured

**IX-17 · close_resolved**

* **ID and handler:** IX-17, close_resolved(). Arguments: none
* **Implements:** REQ-29, REQ-41, REQ-42
* **Use cases:** UC-16
* **Signer:** Anyone
* **Accounts:** caller, terminal request/loan and associated records, empty vaults, recorded rent recipients, PDA authority, token program. Validate each rent recipient against the corresponding recorded payer.
* **Transition:** Delete only Cancelled, Refunded or Settled records satisfying closure invariant; no reopening or identifier reuse.
* **CPIs:** Close empty token vaults to recorded payers; return program-account rent to recorded payers. No authority to redirect residual tokens. Receipt mint/token accounts are independent of this cleanup; outstanding receipt supply cannot block it.
* **Errors:** InvalidState, OutstandingObligations, VaultNotEmpty, InvalidAccount

### Accounts

// Created by IX-01; parameters updated by IX-02 and IX-03. Counters/oracle updates depend on the handlers below.
pub struct Market {  
    pub admin: Pubkey,  
    pub usdc\_mint: Pubkey,  
    pub collateral\_mint: Pubkey,  
    pub feed\_id: \[u8; 32\],  
    pub volatility\_buffer\_bps: u16,  
    pub fee\_bps: u16,  
    pub max\_loan\_cap: u64,  
    pub ltv\_tiers: \[u16; 3\],  
    pub paused: bool,  
    pub oracle\_status: OracleStatus, // Fresh, Stale, Invalid  
    pub last\_price: u64,  
    pub last\_conf: u64,  
    pub last\_publish: i64,  
    pub request\_seq: u64,  
    pub loan\_seq: u64,  
    pub drawdown\_window\_seconds: u64, // Initial version: 86,400; accepted loan deadlines are snapshotted.
    pub funding\_window\_seconds: u64, // Initial version: 604,800.  
    pub bump: u8,  
}

// Created by IX-04  
pub struct LoanRequest {  
    pub borrower: Pubkey,  
    pub collateral\_amount: u64,  
    pub loan\_amount: u64,  
    pub interest\_rate\_bps: u16,  
    pub duration\_seconds: u64,  
    pub loan: Option<Pubkey>, // One accepted loan per request.
    pub rent\_payer: Pubkey,  
    pub status: RequestStatus, // Open, Accepted, Cancelled; expiry is a guard on Accepted loan funding.  
    pub bump: u8,  
}

pub struct Loan {  
    pub borrower: Pubkey,  
    pub original\_lender: Pubkey, // Immutable funding signer; unset/default until funding.     
    pub collateral\_amount: u64,  
    pub principal: u64,  
    pub interest: u64,  
    pub fee: u64,  
    pub duration\_seconds: u64,
    pub accepted\_at: i64,
    pub funding\_deadline: i64,
    pub funded\_at: Option<i64>,
    pub drawn\_at: Option<i64>,
    pub maturity: Option<i64>,  
    pub draw\_deadline: Option<i64>,  
    pub state: LoanState, // Accepted, Funded, Active, Repaid, Defaulted, Liquidated, Cancelled, Refunded, Settled  
    pub request: Pubkey,
    pub rent\_payer: Pubkey,
    pub lender\_entitlement: u64, // Recorded amount; lender_resolved prevents duplicate payment.
    pub lender\_resolved: bool,
    pub surplus\_resolved: bool,
    pub fee\_paid: u64, // Actual fee paid, including partial default recovery.
    pub collateral\_resolved: bool,
    pub principal\_loss: u64,
    pub interest\_loss: u64,
    pub sale\_proceeds: u64,  
    pub surplus: u64,  // Remaining funds claimable by borrower after default and sale of collateral   
    pub bump: u8,  
}

Account fields above are a specification model, not final serialized layouts. Vault creation must also persist each vault rent payer. Loan/request linkage, receipt mint binding and vault identities require account constraints in the custody design.

#### Acceptance scenarios for original-lender entitlement

- Transfer the receipt to another wallet: that wallet cannot claim or initiate lender-only actions; the original lender still can.
- Destroy or omit the receipt: original lender repayment/recovery claims still succeed with valid state and unclaimed entitlement.
- After either original-lender claim succeeds, another claim fails without transferring funds, regardless of receipt balances.
- Borrower alone refunds an expired undrawn loan while lender is offline; lender alone can trigger the same fixed-recipient outcome. The second attempt fails.
- Liquidation with zero recovery records the loss and resolves the lender entitlement automatically; zero surplus also resolves automatically. If no obligations remain, enter Settled without an empty claim.
- Close a financially resolved loan with a surviving receipt: closure succeeds if vault/account cleanup conditions pass. A positive unclaimed entitlement or unexpected vault balance still blocks closure.
- Funded drawdown succeeds during pause if its other checks pass. At maturity repayment succeeds and default marking fails; strictly afterward the inverse applies.

### Red-team log

| ID | AI flagged | Decision | Why |
| :---- | :---- | :---- | :---- |
| Accounts | The interest rate is missing from loan origination | Accepted | Added interest\_rate\_bps to the LoanRequest account |
| REQ-27 | Oracle health is undefined | Accepted | The oracle needs to specify the maximum price age to determine freshness, also the decimal prices are missing from the oracle config |

