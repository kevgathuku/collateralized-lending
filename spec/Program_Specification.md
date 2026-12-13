# **Program Specification: RWA Collateralized Lending Protocol**

### Overview

A decentralised, fixed-term lending protocol on Solana that allows users to borrow USDC against tokenized RWAs. Lenders are matched with borrowers that match their risk profile and lend directly to them

### Scope

In Scope:

- A single collateral asset represented by Mock SPCX on devnet, with USDC as the lending asset; see the asset profile below  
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

### Asset and deployment profile

| Role | Initial devnet asset | Token program | Decimals / constraints |
| :---- | :---- | :---- | :---- |
| Collateral | Clearly labeled Mock SPCX; devnet mint address selected in deployment configuration | Token-2022 | 6 decimals; ordinary transfer behavior for initial lifecycle validation |
| Lending and settlement | Configured devnet USDC mint | Classic SPL Token | Read and validate mint decimals; all principal, repayment and proceeds use this same mint |
| Informational receipt | Distinct mint for each funded loan | Classic SPL Token | 0 decimals; issue exactly one token, then disable further issuance |

Mainnet SPCX reference: `SPCXxcqXj6e5dJDVNovHN8744zkbhM2bYudU45BimGb`, Token-2022, 6 decimals. This reference must not be used as the devnet collateral address. Mock SPCX is a test representation without underlying-asset backing; it validates the lending lifecycle and basic Token-2022 custody, not compatibility with actual SPCX extensions or issuer controls. No devnet mints are created by this specification.

Initialization pins collateral and USDC mint addresses, their owning token program IDs, mint decimals, and the treasury wallet. The receipt program is classic SPL Token. These identities are immutable for that market; changing an asset, its program or treasury requires a new market. The bootstrap admin public key must be fixed in deployment configuration and enforced by the on-chain program; a client-supplied key or a check only in deployment scripts is insufficient. The authorized bootstrap signer becomes the initial market admin. Reject unauthorized initialization and reinitialization.

**Pending:** actual deployment keys and devnet mint addresses; Mock SPCX mint/freeze authority settings; the explicit collateral mint/account extension allowlist and corresponding initialization/transfer handling. Actual SPCX compatibility is not approved by the mock decision. These pending policies must be resolved before treating collateral integration as implementation-ready.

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
| UC-16 | Close resolved accounts | Anyone | Close eligible records and empty loan vaults; return their rent to recorded payers. Recipient-owned ATAs remain independent. |

### Requirements

| ID | Requirement | Traces to | Test |
| :---- | :---- | :---- | :---- |
| REQ-13 Behaviour | When a borrower submits a loan request, the program shall value the collateral using an oracle price and available liquidity (quantity \* oracle price \* (1- volatility\_buffer) | UC-01, UC-02, UC-12 | Given a loan request with a collateral of 100 SPCX and an oracle price of \$125 and a volatility buffer of 10%, the collateral shall be valued at \$11,250 |
| REQ-14 Behaviour | When the program evaluates the loan request, it shall limit the quote to the maximum LTV configured | UC-01, UC-02, UC-12 | Given a collateral of 100 SPCX and an oracle price of \$125 and a volatility buffer of 10% and a max LTV of 50% the program shall generate a loan quote of \$5,625 |
| REQ-15 Access | The program shall only allow the original borrower to cancel and redeem the collateral for an unfunded loan | UC-04 | Given Borrower A with a deposited collateral of 100 SPCX, when Borrower B tries to redeem the collateral, the request is refused and no collateral moves |
| REQ-16 Refusal | The program shall only allow drawing down on loans with the collateral secured | UC-06 | Given no collateral is deposited, the program shall not allow drawing down  |
| REQ-17 Behaviour | Funding atomically records the original lender, transfers principal and issues exactly one informational receipt in a distinct classic SPL mint with zero decimals; revoke further mint authority in the same transaction. | UC-05 | Receipt supply is one at issuance, mint authority is None afterward; failed transfer/mint/revocation leaves the loan unfunded. Later transfer/burn does not alter entitlement; burned receipts are not reissued. |
| REQ-18 Behaviour | When a borrower repays a loan, the program shall split the proceeds to the principal amount, interest, protocol fee and release the collateral | UC-07 | Given the borrower repays the loan, the funds shall be used to repay the principal, interest and fees then release the collateral to the borrower |
| REQ-19 Access | Only the recorded original lender may sign to claim an unclaimed repayment entitlement. Payment and consumption of the entitlement are atomic; receipt possession and burning are not required. | UC-08 | Wrong signer fails with Unauthorized even if holding the receipt; original lender can claim without it; repeat claim fails. |
| REQ-20 Behaviour | Anyone may mark an unpaid Active loan Defaulted only when on-chain Unix time is strictly greater than maturity. | UC-09 | At maturity default fails; one second after it succeeds; failed marking moves no assets; Repaid loans cannot default. |
| REQ-21 Behaviour | Successful repayment transitions Active to Repaid atomically, releases collateral, and preserves the account for lender claims. Account closure is a separate action. | UC-07, UC-08, UC-16 | Repaid rejects further repayment, drawdown and default; claim_repay remains available. |
| REQ-22 Behaviour | Only the deployment-authorized bootstrap admin may initialize a market once; origination requires initialized valid configuration. | UC-11, UC-01, UC-03, UC-05 | Unauthorized first initialization and reinitialization fail. No origination against an uninitialized market. |
| REQ-23 Access | Only the recorded market admin may update permitted risk parameters or pause state; collateral/USDC mint and program identities, decimals and treasury are immutable. | UC-11 | Non-admin updates fail; attempts to change immutable identities fail even for admin. Existing agreed loan terms do not change. |
| REQ-24 Access | The program shall only allow the borrower who has deposited the collateral to draw down the loan | UC-06 | When the request is valid and the oracle is not stale and the loan is funded, the program shall allow the borrower to draw down the loan |
| REQ-25 Behaviour | At or after the 24-hour drawdown deadline, borrower or original lender may independently refund an undrawn Funded loan: principal to original lender, collateral to borrower, entitlement extinguished, state Refunded. | UC-14 | Either party succeeds without the other signing or presenting a receipt; before deadline fails; repeat refund fails. No interest or fee is charged. |
| REQ-26 Behaviour | In Liquidated, borrower may claim recorded surplus once, with no expiry and in either claim order. | UC-15 | Lender claiming first cannot block surplus. Zero surplus is resolved automatically. Last resolved obligation permits Settled. |
| REQ-27 Rule | The program shall only allow loan quoting when the oracle is available and healthy | UC-01, UC-02, UC-03, UC-05, UC-06, UC-12, UC-13 | Given the oracle is unavailable or stale, the program shall not generate an invalid loan quote, allow funding or drawdown of loans |
| REQ-28 Rule | Initialization and parameter updates shall reject invalid or incomplete configuration using the validation contract below. | UC-11 | Boundary values pass only within specified bounds; invalid input leaves configuration unchanged. |
| REQ-29 Rule | Every instruction shall validate its authorization, accounts, inputs, and allowed state; unsuccessful instructions shall leave program state and token balances unchanged. Consumed claims and completed transitions cannot execute twice. | UC-01 through UC-16, where applicable | Wrong signer/account/mint, invalid state, arithmetic failure, insufficient funds, or failed CPI rejects atomically. Repeated successful transfers or claims cannot pay twice. |
| REQ-30 Behaviour | Sale from Defaulted records actual USDC proceeds and allocates lender principal, lender interest, fee, then surplus; enter Liquidated if claims remain, otherwise Settled. | UC-09 | Failed sale or proceeds below minimum leaves Defaulted and assets unchanged. Successful sale cannot repeat; allocations sum to actual proceeds. Zero entitlements resolve automatically. |
| REQ-31 Access | In Liquidated, only the original lender may sign to claim positive recorded recovery once, independently of borrower surplus and with no expiry. Zero recovery is resolved automatically during liquidation. | UC-10 | Transferred receipt grants no claim; destroyed receipt cannot block payment. Zero recovery needs neither signature nor burn. Last resolved obligation permits Settled. |
| REQ-36 Rule | Every state-changing instruction validates current request/loan state against the transition table. | UC-01 through UC-16 | Any request/loan lifecycle transition absent from the table fails atomically with InvalidState. Market configuration and oracle updates follow their own validation contracts. |
| REQ-37 Behaviour | Successful drawdown alone activates a Funded loan and sets maturity to drawn_at + duration_seconds. | UC-06 | Failed USDC transfer leaves Funded and maturity unset; successful drawdown enters Active. |
| REQ-38 Rule | Drawdown occurs at most once, strictly before its deadline. | UC-06, UC-14 | Before deadline succeeds once; at or after deadline fails; refund is eligible at equality. |
| REQ-39 Rule | Active loans never return to origination states or enter Cancelled/Refunded. | UC-06, UC-07, UC-09 | Attempts to fund, cancel, or refund an Active loan fail. |
| REQ-40 Rule | Repayment and default settlement are mutually exclusive. Repayment requires Active and now <= maturity; default marking requires Active and now > maturity; sale requires Defaulted. | UC-07, UC-09 | At maturity only repayment is eligible; after maturity repayment fails even before mark_default executes. |
| REQ-41 Rule | Cancelled, Refunded and Settled records cannot reopen. Claims in Repaid/Liquidated do not resume borrowing. | UC-04, UC-08, UC-10, UC-14, UC-15 | Repeated terminal transitions fail; independent outstanding claims remain executable. |
| REQ-42 Rule | Close only after entitlements, fees, collateral and vault assets are resolved; empty vaults before closing; return rent of protocol records/vaults to their recorded payers. Recipient-owned ATAs follow normal owner-controlled closure rules. Receipt possession/supply/burning cannot block loan closure. | UC-16 | Outstanding entitlement or vault asset blocks closure. Surviving receipts do not. Paying to create another recipient ATA gives no right to its rent; caller cannot redirect protocol-account rent. |
| REQ-43 Rule | Receipts are transferable informational tokens, not bearer claims; transfer or destruction cannot change entitlement, refund eligibility or account closure. | UC-05, UC-08, UC-10, UC-14, UC-16 | A recipient of a transferred receipt cannot claim; the original lender remains eligible without a receipt. No secondary trading feature is provided. |
| REQ-44 Access | Each loan/request must be bound to its originating market, and each loan to its one accepted request; validate program ownership, PDA derivation and stored relationships. | UC-01, UC-03 through UC-10, UC-14 through UC-16 | Substitute a different market/request/loan and fail atomically, even for the same borrower. |
| REQ-45 Rule | Each loan has a separate collateral vault, USDC vault and program-controlled authority derived from its identity; no admin withdrawal override. | UC-03 through UC-10, UC-14 through UC-16 | Other-loan vaults and wrong mint/program/authority fail; admin signature cannot bypass custody constraints. |
| REQ-46 Rule | Each token mint and account must use its configured canonical token program: Token-2022 collateral, classic SPL USDC/receipts. | UC-03 through UC-10, UC-11, UC-14 through UC-16 | Substituted program, unsupported mint/program pairing or wrong decimals fails before token movement. |
| REQ-47 Rule | Borrower, lender and treasury payouts use the recorded recipient's canonical ATA for the configured mint and token program, validating address, token-account authority, mint and program owner. | UC-04, UC-06 through UC-10, UC-14, UC-15 | Another account is rejected even if owned by the recipient; wrong token-account authority also fails even at the expected address. |
| REQ-48 Behaviour | The acting signer funds required account creation and missing payout ATAs; there is no separate rent sponsor. | UC-01, UC-03 through UC-10, UC-11, UC-14, UC-15 | Refund/claim can create recipient ATAs without recipient co-signature. Insufficient payer funds or invalid existing accounts fails atomically. |
| REQ-49 Rule | Treasury wallet is fixed at initialization and fees go only to its canonical configured USDC ATA. | UC-07, UC-09, UC-11 | Treasury substitution and rotation are rejected. Missing treasury ATA may be created by the acting signer; failed fee transfer rolls back the financial action. |

#### Validation and failure contract

REQ-28 and REQ-29 apply alongside each instruction's listed requirements; REQ-44 through REQ-49 apply wherever their account roles are used. Validate signer identity, account ownership and association, PDA authority, token mint and destination, state, and input bounds. All arithmetic must be checked; arithmetic failure returns `ArithmeticError`. Invalid account relationships return `InvalidAccount`; incorrect mints return `InvalidMint`. Missing or internally inconsistent required configuration returns `InvalidConfiguration`. The per-handler error lists below are supplemented by these common errors and by the applicable validation rows. Propagate token/swap CPI failures atomically, including insufficient balance, frozen accounts, and failed transfers. Transaction fees are outside the unchanged-token-balance guarantee.

The rules below distinguish specified bounds from policy decisions still needed. A pending policy is an implementation blocker for the affected instruction; it is not permission to choose a default silently.

| ID | Validation / failure case | Rule and acceptance criteria | Instructions / requirements |
| :---- | :---- | :---- | :---- |
| V-01 | Market configuration | Enforce bootstrap identity and one-time initialization. Mint/program/decimal and treasury identities are pinned; risk bps remain in 0–10,000 inclusive. **Pending:** stricter business bounds, scalar max LTV versus tiers, remaining parameter fields and market identity/version derivation for replacement markets. | IX-01, IX-02; REQ-22, REQ-23, REQ-28 |
| V-02 | Amounts and arithmetic | Zero collateral or principal fails with `InvalidAmount`; principal above the configured cap or calculated LTV cap fails with `LtvExceeded`. Check decimal conversion, multiplication, division, and sums for overflow. **Pending:** rounding direction and supported decimal ranges. | IX-04, IX-05, IX-08; REQ-13, REQ-14, REQ-29 |
| V-03 | Duration and interest | Duration is positive and in seconds, within configured inclusive bounds. Full fixed-term interest and fee apply even to early repayment. **Pending:** duration limits, rate basis and limits, origination rate argument, and rounding. | IX-04, IX-05, IX-08; REQ-29 |
| V-04 | Expiry and drawdown | Accepted offer expires 604,800 seconds after acceptance; funding requires now < funding_deadline. Drawdown requires Funded and now < funded_at + 86,400. Refund requires Funded and now >= draw_deadline. Check one second before, at and after deadlines. | IX-05, IX-08, IX-09, IX-10; REQ-24, REQ-25, REQ-38 |
| V-05 | Oracle health | Reject missing data with `OracleUnavailable`, invalid feed/price/encoding with `OracleInvalid`, and data older than the permitted age with `OracleStale`. Do not trust cached Fresh status without checking observation age. **Pending:** provider verification, maximum age, confidence threshold, decimals, future-time tolerance, and whether a failed refresh records health or simply rejects. Check exact freshness boundary as well as either side. | IX-04, IX-05, IX-06, IX-08, IX-09; REQ-27 |
| V-06 | Pause | Pause blocks IX-04, IX-05 and IX-08 only. Drawdown, cancellation, refund, repayment, refresh, default, claims and cleanup remain available subject to their own guards. Uninitialized market fails operational instructions. | IX-01 through IX-17; REQ-22, REQ-23, REQ-29 |
| V-07 | Repayment | Require Active and now <= maturity; transfer exactly principal + fixed interest + fee; no partial repayment or excess debit. Before/on maturity allowed; after maturity returns RepaymentExpired. Full payment and collateral release are atomic. Enter Repaid and retain claim records. | IX-11, IX-12; REQ-18, REQ-21, REQ-40 |
| V-08 | Default and sale | Permissionless mark_default requires Active and now > maturity. Lender sale requires Defaulted; sale failure preserves Defaulted. Default marking never transfers assets. **Pending:** permitted swap route, enforced slippage/minimum-proceeds policy and liquidation oracle policy. | IX-13, IX-16; REQ-20, REQ-30, REQ-40 |
| V-09 | Claims and refunds | Repayment requires Repaid and original-lender signature; positive recovery requires Liquidated and original-lender signature; surplus requires recorded borrower signature. Enforce independent resolution flags with no expiry. Zero recovery/surplus resolves automatically during liquidation. Expired undrawn refund requires either borrower or original lender, never both. No financial operation requires receipt possession or burn. | IX-10, IX-12, IX-14, IX-15; REQ-19, REQ-25, REQ-26, REQ-31, REQ-43 |
| V-10 | Terms and custody | Enforce market/request/loan binding, separate loan vaults and authority, canonical payout ATAs, pinned mint/program identities, and recorded recipients. Reject expected-term mismatch or unsecured collateral. **Pending:** exact PDA seed/bump scheme, request-ID allocation, account sizes/final layouts and terms version encoding. Accepted terms remain immutable. | IX-04 through IX-17 as applicable; REQ-16, REQ-24, REQ-29, REQ-44 through REQ-49 |
| V-11 | Receipt issuance | Distinct loan-bound classic SPL mint, zero decimals, initial supply zero; funding mints one receipt to original lender ATA and sets mint authority None atomically. Never remint after transfer or burn. Receipt ownership never authorizes payout or closure. **Pending:** receipt mint PDA seed/bump scheme. | IX-08; REQ-17, REQ-43, REQ-46 |
| V-12 | Account creation and rent | Acting signer pays required creation; validate existing ATAs, create missing ones through canonical Associated Token Program. Record protocol-account/vault payers; exclude recipient-owned ATAs and independently owned receipt token accounts from loan cleanup. | IX-01, IX-04, IX-05, IX-07 through IX-15, IX-17; REQ-42, REQ-47, REQ-48 |
| V-13 | Token-2022 policy | Six-decimal Mock SPCX is the initial collateral; USDC and receipt mints are classic SPL. **Pending:** collateral extension allowlist, required account extensions/space, mint/freeze authorities, and changed-authority/extension handling. Do not silently accept unsupported extensions or claim actual SPCX parity. | IX-01, IX-05, IX-07 through IX-11, IX-13, IX-17; REQ-28, REQ-46 |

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
| Cancelled / Refunded / Settled | close_resolved | Permissionless closure only after all entitlements and assets are resolved; close empty vaults and records, refund protocol-record/vault rent to each recorded payer. An Accepted request may close together with its terminal associated loan; it cannot close independently while that loan is live. |

Cancelled, Refunded and Settled cannot reopen. Claims never expire. The original lender is the immutable funding signer recorded on the loan; receipt transfers or destruction never change the creditor. Only that lender signs positive lender claims; destinations must be USDC accounts owned by that lender. Borrower claims require the recorded borrower. Each payment atomically marks its entitlement resolved, independently of the other party. Surviving receipts convey no financial rights, including after loan closure, and cannot authorize creation or reopening of any obligation.

Zero lender recovery and zero borrower surplus are marked resolved automatically during liquidation without signatures or transfers. Receipt possession and burning are never financial preconditions; optional holder-authorized burning is independent token cleanup and cannot be required by a claim, refund or closure transaction. Lost receipts cannot lock funds. Inaccessible wallets with positive entitlements still keep accounts open; no administrative claim recovery, confiscation or expiry is provided.

On repayment, set lender_entitlement = principal + interest, lender_resolved = false and surplus = 0 with surplus_resolved = true; fee and collateral disposition complete in the repayment transaction. On undrawn refund, mark financial entitlements resolved only after returning both assets; receipt state is irrelevant. On liquidation, set each resolution flag from its allocated entitlement (zero means resolved); successful claims atomically consume their recorded entitlement using the corresponding flag.

For sale proceeds S, allocate sequentially: principal_paid = min(S, principal); interest_paid = min(S − principal_paid, interest); fee_paid = min(S − principal_paid − interest_paid, fee); surplus = S − principal_paid − interest_paid − fee_paid. Store lender recovery as principal_paid + interest_paid. Record principal_loss = principal − principal_paid and interest_loss = interest − interest_paid. Unrecovered debt is lender loss, not an outstanding claim against protocol funds. If all entitlements are zero/resolved and fee/collateral disposition is complete, enter Settled in the same sale transaction without a separate empty-claim call. No additional interest or late fee accrues. Pay fee_paid to treasury in the sale transaction; failed treasury transfer rolls the sale back.

Settled describes financial completion, not account deletion. Account cleanup requires zero vault balances, resolved collateral, paid fees and resolved lender/borrower entitlements; receipt supply and receipt token accounts are excluded from loan closure conditions. Unexpected vault deposits block closure until their disposition is specified; cleanup cannot redirect them. Loan/request identifiers must not be reused to reopen a closed obligation. Record rent payers for protocol records and vaults; recipient-owned ATAs follow the separate ownership and rent rules below.

The confirmed pause and maturity boundaries retain the approved defaults: funded drawdown remains available during a pause subject to oracle, collateral and deadline checks; repayment is allowed at maturity and default only afterward. See [the glossary](../GLOSSARY.md), [funded drawdown ADR](../docs/adr/0001-preserve-funded-drawdown-during-pause.md), and [original lender entitlement ADR](../docs/adr/0002-bind-entitlement-to-original-lender.md).

Account decisions are recorded in [custody and payouts](../docs/adr/0003-isolate-loan-custody-and-pin-payouts.md), [bootstrap authorization](../docs/adr/0004-authorize-market-bootstrap.md), [receipt issuance](../docs/adr/0005-issue-one-informational-receipt-per-loan.md), [immutable assets and treasury](../docs/adr/0006-pin-market-assets-and-treasury.md), and [token program selection](../docs/adr/0007-use-token-2022-collateral-and-classic-payment-tokens.md).

### Common account constraints

Distinguish account **program owner** from token-account **authority**. Market/request/loan records are owned by this lending program. Each mint and token account is owned by its pinned canonical token program; loan vault token authorities are the expected per-loan PDA. Validate both types of ownership. Validate canonical System and Associated Token Program IDs on every creation CPI; reject caller-selected alternatives.

For every loan instruction, validate the market account, `request.market`, `loan.market`, `loan.request`, request-to-loan association and recorded borrower where those records are supplied. Validate each supplied vault against the loan's derivation, mint, owning token program and authority PDA. Two loans owned by the same borrower still cannot share or substitute vaults. No admin signature grants a vault withdrawal bypass. Exact derivation seeds, bump persistence and non-reused identifier allocation remain pending; relationships here are mandatory regardless of that scheme.

Payout ATAs are derived from recipient wallet, mint and that mint's token program via the canonical Associated Token Program. Check token-account authority as well as derived address, program owner and mint. USDC drawdown goes to borrower ATA; repayments/recovery to original lender ATA; collateral cancellation/refund/repayment returns go to borrower collateral ATA; surplus to borrower USDC ATA; fees to treasury USDC ATA. Source accounts also require correct mint/program and authorized debit; the payout-only ATA rule does not impose a new source-account restriction.

The acting signer is payer for required creation: bootstrap admin for initialization, borrower for request/acceptance/repayment/cancellation, funding lender for funding and receipt issuance, original lender for lender claims/sale, borrower for surplus, and the initiating borrower or original lender for expired refund. When a payout ATA is absent, create it idempotently at that signer's expense without a recipient signature. Validate an existing account rather than overwrite/reinitialize it. System/Associated Token Program creation can therefore accompany a financial handler even when its core transfer CPI list below only describes token movement. No separate sponsor role is supported.

Record each protocol record/vault payer at creation; closure refunds that account's rent to that stored payer. Payment of another person's ATA creation rent is not a refundable protocol entitlement: its recipient owns the ATA and controls its normal closure. User payout ATAs, receipt ATAs and surviving informational receipt mints are not closed by loan cleanup. Actual protocol-record/vault sizing, extension-specific extra accounts and liquidation route accounts remain pending.

### Architecture

**IX-01 · init\_market**

* **ID and handler:** IX-01, init\_market(). Arguments: max\_ltv, fee\_bps, feed\_id, volatility\_buffer\_bps, paused, treasury_wallet  
* **Implements:** REQ-22, REQ-28  
* **Use cases:** UC-11
* **Signer:** Program Admin  
* **Accounts:** bootstrap admin (signer, mutable payer), market PDA (init), configured collateral and USDC mints, collateral Token-2022 program, classic SPL Token program, fixed treasury wallet, canonical System Program. Validate deployment-pinned bootstrap key and supplied mint owners/decimals.
* **CPIs:** System Program account creation for market; validate mint/program/treasury identities before committing initialization.  
* **Errors:** Unauthorized, InvalidMint, InvalidTokenProgram, InvalidParams, InvalidConfiguration, MarketAlreadyInitialized
* **Off-chain:** App indexes the oracle for previews of loan quotes

**IX-02 · set\_market\_params**

* **ID and handler:** IX-02, set\_market\_params(). Arguments: max\_ltv, fee\_bps, feed\_id, volatility\_buffer\_bps, paused  
* **Implements:** REQ-23, REQ-28  
* **Use cases:** UC-11
* **Signer:** Program Admin  
* **Accounts:** admin (signer), market (mutable). Only mutable risk/fee/oracle/pause fields may change; asset/program/decimal identities and treasury are immutable.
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
* **Accounts:** borrower (signer, mutable payer), market (mutable if sequence allocation is used), request PDA (init), canonical System Program; oracle accounts required by the quote design remain pending. Bind request.market and borrower; request-ID allocation remains pending.
* **CPIs:** System Program request-account creation paid by borrower.  
* **Errors:** InvalidAmount, InvalidDuration, InvalidInterestRate, InvalidConfiguration, LtvExceeded, MarketUnavailable, OracleUnavailable, OracleInvalid, OracleStale
* **Off-chain:** UI is updated to list the open requests

**IX-05 · accept\_and\_deposit**

* **ID and handler:** IX-05, accept\_and\_deposit(). Arguments: max\_loan: u64  
* **Implements:** REQ-13, REQ-14, REQ-27, REQ-29  
* **Use cases:** UC-03, UC-12
* **Transition:** Open request → Accepted loan; atomic collateral deposit and terms acceptance.
* **Signer:** borrower  
* **Accounts:** borrower (signer, mutable payer), market, request (mutable), loan (init), borrower collateral source, loan collateral vault (init), per-loan authority PDA, collateral mint, collateral Token-2022 program, canonical System Program. Initialize loan-market-request relationships and record each protocol account payer; extension-specific creation accounts remain pending.
* **CPIs:** Create program loan/vault accounts using canonical programs, then Token-2022 transfer_checked (borrower source → loan collateral vault). Atomic creation, deposit and acceptance; extension sizing/handling remains pending in V-13.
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
* **Accounts:** borrower (signer, mutable payer), market, request (mutable), associated Accepted loan if any, loan collateral vault, borrower canonical collateral ATA, collateral mint, loan authority PDA, Token-2022 program, canonical System and Associated Token Programs. Draft cancellation has no loan vault or collateral payout.
* **CPIs:** If accepted, Token-2022 transfer_checked (loan collateral vault → borrower canonical collateral ATA); create missing ATA at borrower expense. Draft cancellation has no collateral transfer.
* **Errors:** Unauthorized, InvalidState (funded or already cancelled); token CPI errors
* **Off-chain:** UI removes the loan request from open requests

**IX-08 · fund\_loan**

* **ID and handler:** IX-08, fund\_loan(). Arguments: expected\_collateral: u64, expected_duration_seconds: u64, expected\_fee: u64  
* **Implements:** REQ-17, REQ-27, REQ-29  
* **Use cases:** UC-05
* **Transition:** Accepted → Funded; funding_deadline guard; sets funded_at and draw_deadline.
* **Signer:** lender  
* **Accounts:** lender (signer, mutable payer), market, accepted request/loan, lender USDC source, loan USDC vault (init if absent), collateral vault for custody checks, both asset mints/programs, loan authority PDA, distinct receipt mint (init), original lender receipt ATA, receipt mint authority PDA, canonical System and Associated Token Programs. Bind receipt mint to loan; record protocol-account payers.
* **CPIs:** Create needed protocol accounts/receipt ATA; classic SPL transfer_checked (lender source → loan USDC vault); initialize distinct receipt mint (0 decimals), mint exactly one to original lender receipt ATA and set mint authority None. All steps are atomic. Record original_lender from funding signer and receipt_mint on loan; transfer/burn never changes creditor.
* **Errors:** InvalidState, RequestExpired, TermsMismatch, MarketUnavailable, OracleUnavailable, OracleInvalid, OracleStale; token CPI errors
* **Off-chain:** UI shows loan funded, notification sent to borrower

**IX-09 · draw\_down**

* **ID and handler:** IX-09, draw\_down(). Arguments: expected\_collateral: u64, expected_duration_seconds: u64, expected\_fee: u64  
* **Implements:** REQ-16, REQ-24, REQ-27, REQ-29  
* **Use cases:** UC-06
* **Transition:** Funded → Active; sets drawn_at and maturity only after successful drawdown.
* **Signer:** borrower  
* **Accounts:** borrower (signer, mutable payer), market, loan (mutable), loan USDC and collateral vaults, borrower canonical USDC ATA, configured collateral/USDC mints and programs, loan authority PDA, canonical System and Associated Token Programs; oracle accounts remain pending.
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
* **Accounts:** caller (borrower or original lender; signer, mutable payer), market, loan (mutable), loan USDC/collateral vaults, both configured mints and programs, original lender canonical USDC ATA, borrower canonical collateral ATA, loan authority PDA, canonical System and Associated Token Programs. No recipient co-signature or receipt account.
* **CPIs:** transfer_checked (collateral vault → borrower, USDC vault → original lender); rent returned only by IX-17. No receipt CPI.
* **Errors:** Unauthorized, InvalidState (drawn or already refunded), DrawdownWindowOpen; token CPI errors
* **Off-chain:** UI shows loan refunded and collateral returned

**IX-11 · repay**

* **ID and handler:** IX-11, repay(). Arguments: none  
* **Implements:** REQ-18, REQ-21, REQ-29  
* **Use cases:** UC-07
* **Transition:** Active → Repaid at or before maturity; full fixed repayment only.
* **Signer:** borrower  
* **Accounts:** borrower (signer, mutable payer), market, loan (mutable), borrower USDC source, loan USDC/collateral vaults, treasury wallet and canonical USDC ATA, borrower canonical collateral ATA, both configured mints and programs, loan authority PDA, canonical System and Associated Token Programs.
* **CPIs:** transfer_checked (borrower → USDC vault for principal + interest; borrower → treasury for fee; collateral vault → borrower). All succeed atomically.
* **Errors:** Unauthorized, InvalidState (including already repaid), InvalidRepaymentAmount, RepaymentExpired; token CPI errors
* **Off-chain:** UI shows exact repay amount including fees and interest

**IX-12 · claim\_repay**

* **ID and handler:** IX-12, claim\_repay(). Arguments: none  
* **Implements:** REQ-19, REQ-29  
* **Use cases:** UC-08
* **Transition:** Repaid → Settled after payment consumes the lender entitlement and all obligations are resolved.
* **Signer:** Recorded original lender.
* **Accounts:** original lender (signer, mutable payer), market, loan (mutable), loan USDC vault, original lender canonical USDC ATA, USDC mint, loan authority PDA, classic SPL Token program, canonical System and Associated Token Programs. No receipt account.
* **CPIs:** transfer_checked (loan USDC vault → original lender canonical USDC ATA); atomically consume recorded entitlement. No receipt burn.
* **Errors:** Unauthorized, InvalidState, AlreadyClaimed; token CPI errors
* **Off-chain:** UI shows repayment amount including interest claimable by lender

**IX-13 · settle\_default**

* **ID and handler:** IX-13, settle\_default(). Arguments: min\_proceeds: u64  
* **Implements:** REQ-20, REQ-30, REQ-29  
* **Use cases:** UC-09
* **Transition:** Defaulted → Liquidated after successful sale/allocation; directly to Settled if all entitlements are resolved. Automatically resolve zero entitlements and record losses.
* **Signer:** Recorded original lender  
* **Accounts:** original lender (signer, mutable payer), market, loan (mutable), loan collateral/USDC vaults, configured mints/programs, treasury wallet and canonical USDC ATA, loan authority PDA, canonical System and Associated Token Programs. Approved swap program and route/extension accounts remain pending.
* **CPIs:** Validated swap (collateral vault → configured USDC vault), then allocated fee → treasury. Include route accounts, configured mints, PDA authority, treasury and pinned token programs; exact route constraints remain pending in V-08.
* **Errors:** Unauthorized, InvalidState, LoanNotMatured, InsufficientProceeds; swap/token CPI errors. Liquidation oracle and swap route policy remain pending in V-08.
* **Off-chain:** UI shows settlement result

**IX-14 · claim\_proceeds**

* **ID and handler:** IX-14, claim\_proceeds(). Arguments: none  
* **Implements:** REQ-31, REQ-29  
* **Use cases:** UC-10
* **Transition:** Liquidated → Liquidated or Settled; atomically pay and resolve only the lender entitlement. Zero recovery was already resolved at sale.
* **Signer:** Recorded original lender.
* **Accounts:** original lender (signer, mutable payer), market, loan (mutable), loan USDC vault, original lender canonical USDC ATA, USDC mint, loan authority PDA, classic SPL Token program, canonical System and Associated Token Programs. No receipt account.
* **CPIs:** transfer_checked (loan USDC vault → original lender canonical USDC ATA); atomically consume recorded entitlement. No receipt burn.
* **Errors:** Unauthorized, InvalidState, AlreadyClaimed; token CPI errors
* **Off-chain:** UI shows settlement result

**IX-15 · claim\_surplus**

* **ID and handler:** IX-15, claim\_surplus(). Arguments: none  
* **Implements:** REQ-26, REQ-29  
* **Use cases:** UC-15
* **Transition:** Liquidated → Liquidated or Settled; resolve borrower surplus only.
* **Signer:** borrower  
* **Accounts:** borrower (signer, mutable payer), market, loan (mutable), loan USDC vault, borrower canonical USDC ATA, USDC mint, loan authority PDA, classic SPL Token program, canonical System and Associated Token Programs.
* **CPIs:** transfer_checked (USDC vault → recorded borrower canonical USDC ATA); include USDC mint, PDA authority and classic SPL Token program.
* **Errors:** Unauthorized, InvalidState, NoSurplus, AlreadyClaimed; token CPI errors
* **Off-chain:** UI shows settlement result

**IX-16 · mark_default**

* **ID and handler:** IX-16, mark_default(). Arguments: none
* **Implements:** REQ-20, REQ-29, REQ-36, REQ-40
* **Use cases:** UC-09
* **Signer:** Anyone
* **Accounts:** caller (signer), market, loan (mutable); validate program ownership and loan-market binding.
* **Transition:** Active → Defaulted, only when Clock.unix_timestamp > maturity.
* **CPIs:** None; no oracle or asset movement needed.
* **Errors:** InvalidState, LoanNotMatured

**IX-17 · close_resolved**

* **ID and handler:** IX-17, close_resolved(). Arguments: none
* **Implements:** REQ-29, REQ-41, REQ-42
* **Use cases:** UC-16
* **Signer:** Anyone
* **Accounts:** caller (signer), market, terminal request/loan records, associated empty loan vaults, recorded protocol-account rent recipients, loan authority PDA, pinned collateral Token-2022 and classic SPL Token programs. Validate each rent recipient against the corresponding recorded payer. No recipient-owned ATAs or receipt accounts are closed.
* **Transition:** Delete only Cancelled, Refunded or Settled records satisfying closure invariant; no reopening or identifier reuse.
* **CPIs:** Close empty token vaults to recorded payers; return program-account rent to recorded payers. No authority to redirect residual tokens. Receipt mint/token accounts are independent of this cleanup; outstanding receipt supply cannot block it.
* **Errors:** InvalidState, OutstandingObligations, VaultNotEmpty, InvalidAccount

### Accounts

These are specification models, not final serialized layouts. Fields represent settled identity/ownership constraints; PDA seeds, bumps, request-ID allocation, extension-dependent sizing and terms-version encoding remain pending.

```rust
pub struct Market {
    pub admin: Pubkey, // Initial value is authorized bootstrap signer.
    pub collateral_mint: Pubkey, // Immutable.
    pub collateral_token_program: Pubkey, // Immutable Token-2022 identity.
    pub collateral_decimals: u8, // Immutable; Mock SPCX = 6.
    pub usdc_mint: Pubkey, // Immutable.
    pub usdc_token_program: Pubkey, // Immutable classic SPL Token identity.
    pub usdc_decimals: u8, // Immutable, validated against mint.
    pub receipt_token_program: Pubkey, // Classic SPL Token, not caller-selectable.
    pub treasury_wallet: Pubkey, // Immutable; derive canonical USDC ATA.
    pub rent_payer: Pubkey,
    pub feed_id: [u8; 32],
    pub volatility_buffer_bps: u16,
    pub fee_bps: u16,
    pub max_loan_cap: u64,
    pub ltv_tiers: [u16; 3], // Pending scalar-versus-tiers decision.
    pub paused: bool,
    pub oracle_status: OracleStatus,
    pub last_price: u64,
    pub last_conf: u64,
    pub last_publish: i64,
    pub request_seq: u64,
    pub loan_seq: u64,
    pub drawdown_window_seconds: u64, // Initial version: 86,400.
    pub funding_window_seconds: u64, // Initial version: 604,800.
    pub bump: u8,
}

pub struct LoanRequest {
    pub market: Pubkey,
    pub borrower: Pubkey,
    pub request_id: u64, // Allocation scheme pending; identifiers cannot reopen loans.
    pub collateral_amount: u64,
    pub loan_amount: u64,
    pub interest_rate_bps: u16,
    pub duration_seconds: u64,
    pub loan: Option<Pubkey>, // One accepted loan per request.
    pub rent_payer: Pubkey,
    pub status: RequestStatus, // Open, Accepted, Cancelled.
    pub bump: u8,
}

pub struct Loan {
    pub market: Pubkey,
    pub request: Pubkey,
    pub borrower: Pubkey,
    pub original_lender: Pubkey, // Immutable funding signer; unset until funded.
    pub collateral_vault: Pubkey, // Validate per-loan derivation, mint and authority.
    pub usdc_vault: Pubkey,
    pub vault_authority: Pubkey, // Exclusive per-loan program-controlled PDA.
    pub receipt_mint: Option<Pubkey>, // Distinct mint created on funding.
    pub rent_payer: Pubkey,
    pub collateral_vault_rent_payer: Pubkey,
    pub usdc_vault_rent_payer: Option<Pubkey>, // Record when created.
    pub collateral_amount: u64,
    pub principal: u64,
    pub interest: u64,
    pub fee: u64,
    pub duration_seconds: u64,
    pub accepted_at: i64,
    pub funding_deadline: i64,
    pub funded_at: Option<i64>,
    pub drawn_at: Option<i64>,
    pub maturity: Option<i64>,
    pub draw_deadline: Option<i64>,
    pub state: LoanState, // Accepted, Funded, Active, Repaid, Defaulted,
                         // Liquidated, Cancelled, Refunded, Settled.
    pub lender_entitlement: u64,
    pub lender_resolved: bool,
    pub surplus_resolved: bool,
    pub fee_paid: u64,
    pub collateral_resolved: bool,
    pub principal_loss: u64,
    pub interest_loss: u64,
    pub sale_proceeds: u64,
    pub surplus: u64,
    pub bump: u8,
}
```

Receipt mint supply/burn state is not a claim or loan-closure condition. Receipt token accounts and surviving mint accounts remain independent of loan cleanup. Deployment bootstrap key enforcement and exact vault/mint PDA bumps must be specified in the deployment and derivation scheme; storing a caller-supplied address alone is not validation.

#### Acceptance scenarios for original-lender entitlement

- Transfer the receipt to another wallet: that wallet cannot claim or initiate lender-only actions; the original lender still can.
- Destroy or omit the receipt: original lender repayment/recovery claims still succeed with valid state and unclaimed entitlement.
- After either original-lender claim succeeds, another claim fails without transferring funds, regardless of receipt balances.
- Borrower alone refunds an expired undrawn loan while lender is offline; lender alone can trigger the same fixed-recipient outcome. The second attempt fails.
- Liquidation with zero recovery records the loss and resolves the lender entitlement automatically; zero surplus also resolves automatically. If no obligations remain, enter Settled without an empty claim.
- Close a financially resolved loan with a surviving receipt: closure succeeds if vault/account cleanup conditions pass. A positive unclaimed entitlement or unexpected vault balance still blocks closure.
- Funded drawdown succeeds during pause if its other checks pass. At maturity repayment succeeds and default marking fails; strictly afterward the inverse applies.

#### Acceptance scenarios for account constraints

- Unauthorized wallet cannot initialize the canonical market; duplicate initialization fails.
- Admin cannot replace asset mints, their programs, decimals or treasury on an existing market.
- Loan A supplied Loan B's request, market, collateral vault, USDC vault or authority fails without changes, even when both borrowers match.
- Wrong token program or mint account owner fails. Collateral routes through Token-2022; USDC and receipt operations route through classic SPL Token.
- A recipient-owned noncanonical token account fails as payout destination. A canonical ATA with unexpected authority/mint/program also fails.
- Acting signer creates a missing original lender/borrower/treasury ATA; no recipient co-signature is needed. Insufficient creation funds or a substituted ATA fails atomically.
- Funding issues one zero-decimal loan-specific receipt and removes mint authority atomically; duplicate issuance or reissuance after burn fails.
- Admin cannot transfer collateral or USDC outside valid loan lifecycle operations.
- Protocol-record/vault rent goes only to recorded payer. Loan cleanup cannot close recipient ATAs or reclaim their rent for a different payer.
- Collateral extension/authority acceptance tests remain pending with V-13; no generic Token-2022 compatibility claim is implied.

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

### Red-team log

| ID | AI flagged | Decision | Why |
| :---- | :---- | :---- | :---- |
| Accounts | The interest rate is missing from loan origination | Accepted | Added interest\_rate\_bps to the LoanRequest account |
| REQ-27 | Oracle health is undefined | Accepted | The oracle needs to specify the maximum price age to determine freshness, also the decimal prices are missing from the oracle config |

