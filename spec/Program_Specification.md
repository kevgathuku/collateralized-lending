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
- Secondary market trading for the lenders’ receipt tokens  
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
| UC-07 | Repay loan | Borrower | Repay the principal, interest and protocol fees on maturity and recover the collateral |
| UC-08 | Claim Repayment | Lender | Redeem the lender receipt token for the repaid principal and lender interest |
| UC-09 | Liquidate collateral on unpaid loan | Protocol Operator | Trigger sale of held collateral and deposit recovered USDC into the settlement vault |
| UC-10 | Claim Defaulted Loan | Lender | Redeem the lender receipt token for recovered USDC |
| UC-11 | Configure Protocol | Protocol Operator | Initialise supported assets, maximum allowed Loan To Value (LTV), protocol fees |
| UC-12 | Assess Collateral | Protocol Operator | Fetch oracle prices, assess collateral value and calculate the maximum eligible loan amount |
| UC-13 | Refresh Collateral Prices | Protocol Operator | Refresh oracle prices to ensure valid loan quotes |
| UC-14 | Refund Undrawn Loan | Borrower / Lender | Refund undrawn loans, returning the collateral to borrower and the funded loan amount to the lender |
| UC-15 | Claim Surplus | Borrower | Refund the borrower with any surplus proceeds from a liquidation of an unpaid loan |

### Requirements

| ID | Requirement | Traces to | Test |
| :---- | :---- | :---- | :---- |
| REQ-13 Behaviour | When a borrower submits a loan request, the program shall value the collateral using an oracle price and available liquidity (quantity \* oracle price \* (1- volatility\_buffer) | UC-01, UC-02, UC-12 | Given a loan request with a collateral of 100 SPCX and an oracle price of \$125 and a volatility buffer of 10%, the collateral shall be valued at \$11,250 |
| REQ-14 Behaviour | When the program evaluates the loan request, it shall limit the quote to the maximum LTV configured | UC-01, UC-02, UC-12 | Given a collateral of 100 SPCX and an oracle price of \$125 and a volatility buffer of 10% and a max LTV of 50% the program shall generate a loan quote of \$5,625 |
| REQ-15 Access | The program shall only allow the original borrower to cancel and redeem the collateral for an unfunded loan | UC-04 | Given Borrower A with a deposited collateral of 100 SPCX, when Borrower B tries to redeem the collateral, the request is refused and no collateral moves |
| REQ-16 Refusal | The program shall only allow drawing down on loans with the collateral secured | UC-06 | Given no collateral is deposited, the program shall not allow drawing down  |
| REQ-17 Behaviour | When a loan is funded, the program shall mint a lender receipt token to the lender | UC-05 | Given the lender accepts a loan quote and transfers the loan amount to the program, then the program shall mint a loan receipt token to the lender |
| REQ-18 Behaviour | When a borrower repays a loan, the program shall split the proceeds to the principal amount, interest, protocol fee and release the collateral | UC-07 | Given the borrower repays the loan, the funds shall be used to repay the principal, interest and fees then release the collateral to the borrower |
| REQ-19 Access | The program shall only allow the lender receipt token holder to claim the repayment proceeds, and burn the note | UC-08 | Given the loan has been repaid, the program shall allow only the lender holding the lender receipt token to claim the principal and interest |
| REQ-20 Behaviour | The program shall only consider a loan to be in default when the repayment period has lapsed without repayment | UC-09 | Given a funded loan reaches the maturity date and time without payment, the loan shall enter the defaulted state, allowing seizure and sale of the collateral |
| REQ-21 Behaviour | The program shall close the loan amount on loan repayment | UC-07 | Given a loan is successfully repaid, the program shall close the loan amount |
| REQ-22 Behaviour | The program shall only allow accepting loan requests when configured by an admin with the program parameters  | UC-11 | When the program is configured with the Max LTV, volatility buffer, oracle feed and accepted collateral, fee, then it can allow loan requests |
| REQ-23 Access | The program shall only allow the admin to update market parameters | UC-11 | When the program is already initialized, it shall only allow the admin to update the market params \- oracle feed, Max LTV params, fee, volatility buffer |
| REQ-24 Access | The program shall only allow the borrower who has deposited the collateral to draw down the loan | UC-06 | When the request is valid and the oracle is not stale and the loan is funded, the program shall allow the borrower to draw down the loan |
| REQ-25 Behaviour | The program shall allow funded but undrawn amounts to be recovered, with the collateral being sent back to the borrower and the undrawn loan amount to be sent back to the lender | UC-14 | When the loan request is accepted and the lender has funded the loan but the loan is not drawn down after the configured drawdown window, the program shall allow refunding the undrawn amount and collateral  |
| REQ-26 Behaviour | On collateral sale after a default, the program shall allow any remaining surplus to be claimed by the borrower | UC-15 | When a loan is defaulted and the collateral sold and all fees and interest paid, the program shall allow the borrower to claim any remaining surplus within a defined window |
| REQ-27 Rule | The program shall only allow loan quoting when the oracle is available and healthy | UC-01, UC-02, UC-03, UC-05, UC-06, UC-12, UC-13 | Given the oracle is unavailable or stale, the program shall not generate an invalid loan quote, allow funding or drawdown of loans |

| REQ-28 Rule | Initialization and parameter updates shall reject invalid or incomplete configuration using the validation contract below. | UC-11 | Boundary values pass only within specified bounds; invalid input leaves configuration unchanged. |
| REQ-29 Rule | Every instruction shall validate its authorization, accounts, inputs, and allowed state; unsuccessful instructions shall leave program state and token balances unchanged. Consumed claims and completed transitions cannot execute twice. | UC-01 through UC-15, where applicable | Wrong signer/account/mint, invalid state, arithmetic failure, insufficient funds, or failed CPI rejects atomically. Repeated successful transfers or claims cannot pay twice. |
| REQ-30 Behaviour | Default settlement shall sell collateral and record actual recovered USDC; a sale below the transaction's minimum proceeds shall fail atomically. | UC-09 | A failed swap or proceeds below minimum leaves collateral and loan state unchanged; successful sale records actual proceeds once. Allocation policy remains pending. |
| REQ-31 Access | Only the holder of the loan's valid receipt may claim recorded lender recovery after default settlement; successful claim burns the receipt and consumes the entitlement. | UC-10 | Wrong receipt or unsettled loan fails; successful claim pays recorded recovery once; repeat claim fails. |

#### Validation and failure contract

REQ-28 and REQ-29 apply alongside each instruction's listed requirements. Validate signer identity, account ownership and association, PDA authority, token mint and destination, state, and input bounds. All arithmetic must be checked; arithmetic failure returns `ArithmeticError`. Invalid account relationships return `InvalidAccount`; incorrect mints return `InvalidMint`. Missing or internally inconsistent required configuration returns `InvalidConfiguration`. The per-handler error lists below are supplemented by these common errors and by the applicable validation rows. Propagate token/swap CPI failures atomically, including insufficient balance, frozen accounts, and failed transfers. Transaction fees are outside the unchanged-token-balance guarantee.

The rules below distinguish specified bounds from policy decisions still needed. A pending policy is an implementation blocker for the affected instruction; it is not permission to choose a default silently.

| ID | Validation / failure case | Rule and acceptance criteria | Instructions / requirements |
| :---- | :---- | :---- | :---- |
| V-01 | Market configuration | LTV, fee, and volatility buffer are expressed in bps and must be within 0–10,000 inclusive; values above 10,000 fail with `InvalidParams`. Required mints/feed must identify the supported assets and provider. Reject duplicate initialization. **Pending:** stricter business bounds, scalar max LTV versus `ltv_tiers`, and configuration fields/arguments for the remaining limits. | IX-01, IX-02; REQ-22, REQ-28 |
| V-02 | Amounts and arithmetic | Zero collateral or principal fails with `InvalidAmount`; principal above the configured cap or calculated LTV cap fails with `LtvExceeded`. Check decimal conversion, multiplication, division, and sums for overflow. **Pending:** rounding direction and supported decimal ranges. | IX-04, IX-05, IX-08; REQ-13, REQ-14, REQ-29 |
| V-03 | Duration and interest | Reject duration outside configured inclusive minimum/maximum with `InvalidDuration`; reject interest outside configured bounds with `InvalidInterestRate`. **Pending:** duration units and limits, rate basis and limits, origination rate argument, and interest rounding. Bps notation alone does not impose a 100% interest ceiling. | IX-04, IX-05, IX-08; REQ-29 |
| V-04 | Expiry and drawdown | Expired requests cannot be accepted/funded. Drawn loans cannot be refunded as undrawn; repeated drawdown/refund fails with `InvalidState`. **Pending:** request expiry, clock unit, deadline origin, and equality boundary for drawdown/refund. Acceptance cases must cover immediately before, at, and after each deadline. | IX-05, IX-08, IX-09, IX-10; REQ-24, REQ-25, REQ-29 |
| V-05 | Oracle health | Reject missing data with `OracleUnavailable`, invalid feed/price/encoding with `OracleInvalid`, and data older than the permitted age with `OracleStale`. Do not trust cached Fresh status without checking observation age. **Pending:** provider verification, maximum age, confidence threshold, decimals, future-time tolerance, and whether a failed refresh records health or simply rejects. Check exact freshness boundary as well as either side. | IX-04, IX-05, IX-06, IX-08, IX-09; REQ-27 |
| V-06 | Paused/uninitialized market | Reject new origination when market is unavailable with `MarketUnavailable`. **Pending:** explicit pause matrix for every instruction, including drawdown, refresh, repayment, refund, default settlement, and claims. Do not infer this matrix from the boolean field. | IX-01 through IX-15 as applicable; REQ-22, REQ-23, REQ-29 |
| V-07 | Repayment and repeated calls | Repayment must cover the recorded principal, interest, and fee before releasing collateral. Repaid loan cannot be repaid or defaulted again; lender claims remain available. **Pending:** early/late repayment, exact maturity boundary, excess payment handling, and whether 'close' means state transition or account closure. Loan account cannot be closed while claims depend on it. | IX-11, IX-12; REQ-18, REQ-19, REQ-21 |
| V-08 | Default eligibility and sale | Reject premature default with `LoanNotMatured`, repaid/settled loans with `InvalidState`, and sale proceeds below `min_proceeds` with `InsufficientProceeds`. **Pending:** maturity equality boundary, permitted settlement signer (UC-09 operator versus IX-13 lender), allowed route and slippage policy, and oracle requirements during sale. | IX-13; REQ-20, REQ-30 |
| V-09 | Claims and receipts | Validate receipt mint/loan association and holder authority; reject invalid receipt with `InvalidReceipt`, duplicate claim with `AlreadyClaimed`, and claim before repayment/settlement with `InvalidState`. Surplus requires the recorded borrower and positive unclaimed surplus; use `Unauthorized` or `NoSurplus` otherwise. **Pending:** receipt amount/transferability, recovery allocation, surplus window and equality boundary, and disposition after expiry. | IX-12, IX-14, IX-15; REQ-19, REQ-26, REQ-31 |
| V-10 | Terms and custody | Funding/drawdown must reject differing expected terms with `TermsMismatch`; drawdown with absent/insufficient escrowed collateral fails with `CollateralNotSecured`. Validate vault/mint/authority and recorded recipient on every asset movement. **Pending:** terms snapshot/version, lifecycle transitions, and custody account design. | IX-05, IX-07 through IX-15; REQ-16, REQ-24, REQ-29 |

REQ-27 maps to quoting, funding, and drawdown as stated in its acceptance criterion. Its original UC-09 reference did not specify a liquidation oracle rule; that decision is tracked in V-08.

UC-02 is an off-chain review of the quote and loan terms; it has no separate transaction handler. The mappings below identify the handlers supplying and validating that information. Existing account and CPI lists remain incomplete and must be reconciled in the lifecycle/custody work before implementation.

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

* **ID and handler:** IX-04, create\_request(). Arguments: collateral\_units: u64, loan\_amount: u64, duration: u64  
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
* **Signer:** borrower  
* **Accounts:** borrower (signer); request PDA (seeds \[b"request", market, borrower, request\_id\], mutable), market  
* **CPIs:** None  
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
* **Signer:** borrower  
* **Accounts:** borrower (mutable); spcx\_mint  
* **CPIs:** None  
* **Errors:** Unauthorized, InvalidState (funded or already cancelled); token CPI errors
* **Off-chain:** UI removes the loan request from open requests

**IX-08 · fund\_loan**

* **ID and handler:** IX-08, fund\_loan(). Arguments: expected\_collateral: u64, maturity: i64, expected\_fee: u64  
* **Implements:** REQ-17, REQ-27, REQ-29  
* **Use cases:** UC-05
* **Signer:** lender  
* **Accounts:** lender, loan(mutable), lender\_usdc\_ata(mutable), usdc\_vault(mutable), system\_program  
* **CPIs:** transfer\_checked (lender \-\> usdc\_vault)  
* **Errors:** InvalidState, RequestExpired, TermsMismatch, MarketUnavailable, OracleUnavailable, OracleInvalid, OracleStale; token CPI errors
* **Off-chain:** UI shows loan funded, notification sent to borrower

**IX-09 · draw\_down**

* **ID and handler:** IX-09, draw\_down(). Arguments: expected\_collateral: u64, maturity: i64, expected\_fee: u64  
* **Implements:** REQ-16, REQ-24, REQ-27, REQ-29  
* **Use cases:** UC-06
* **Signer:** borrower  
* **Accounts:** borrower, loan(mutable), usdc\_vault(mutable), borrower\_usdc\_ata(mutable), system\_program  
* **CPIs:** transfer\_checked (vault \-\> borrower)  
* **Errors:** Unauthorized, InvalidState (including already drawn), CollateralNotSecured, DrawdownExpired, TermsMismatch, OracleUnavailable, OracleInvalid, OracleStale; token CPI errors
* **Off-chain:** UI shows loan as drawn

**IX-10 · refund\_expired**

* **ID and handler:** IX-10, refund\_expired(). Arguments: none  
* **Implements:** REQ-25, REQ-29  
* **Use cases:** UC-14
* **Signer:** borrower / lender  
* **Accounts:** loan(mutable), usdc\_vault(mutable), lender\_usdc\_ata(mutable), system\_program  
* **CPIs:** transfer\_checked (collateral\_vault \-\> borrower, loan\_rent \-\> borrower, usdc\_vault \-\> lender)  
* **Errors:** Unauthorized, InvalidState (drawn or already refunded), DrawdownWindowOpen; token CPI errors
* **Off-chain:** UI shows loan refunded and collateral returned

**IX-11 · repay**

* **ID and handler:** IX-11, repay(). Arguments: none  
* **Implements:** REQ-18, REQ-21, REQ-29  
* **Use cases:** UC-07
* **Signer:** borrower  
* **Accounts:** borrower, loan(mutable), usdc\_vault(mutable), borrower\_usdc\_ata(mutable), treasury\_ata(mutable),collateral\_vault(mutable), borrower\_collateral\_ata(mutable)  
* **CPIs:** transfer\_checked (collateral\_vault \-\> borrower, borrower \-\> usdc\_vault)  
* **Errors:** Unauthorized, InvalidState (including already repaid), InvalidRepaymentAmount; token CPI errors
* **Off-chain:** UI shows exact repay amount including fees and interest

**IX-12 · claim\_repay**

* **ID and handler:** IX-12, claim\_repay(). Arguments: none  
* **Implements:** REQ-19, REQ-29  
* **Use cases:** UC-08
* **Signer:** lender  
* **Accounts:** lender, loan(mutable), usdc\_vault(mutable)  
* **CPIs:** transfer\_checked (collateral\_vault \-\> borrower, borrower \-\> usdc\_vault)  
* **Errors:** InvalidState, InvalidReceipt, AlreadyClaimed; token CPI errors
* **Off-chain:** UI shows repayment amount including interest claimable by lender

**IX-13 · settle\_default**

* **ID and handler:** IX-13, settle\_default(). Arguments: min\_proceeds: u64  
* **Implements:** REQ-20, REQ-30, REQ-29  
* **Use cases:** UC-09
* **Signer:** lender  
* **Accounts:** lender, loan(mutable), usdc\_vault(mutable), collateral\_vault(mutable)  
* **CPIs:** transfer\_checked (collateral\_vault \-\> borrower, borrower \-\> usdc\_vault)  
* **Errors:** Unauthorized, InvalidState, LoanNotMatured, InsufficientProceeds; swap/token CPI errors. Authorization and oracle policy remain pending in V-08.
* **Off-chain:** UI shows settlement result

**IX-14 · claim\_proceeds**

* **ID and handler:** IX-14, claim\_proceeds(). Arguments: none  
* **Implements:** REQ-31, REQ-29  
* **Use cases:** UC-10
* **Signer:** lender  
* **Accounts:** lender, loan(mutable), usdc\_vault(mutable), collateral\_vault(mutable)  
* **CPIs:** transfer\_checked (collateral\_vault \-\> borrower, borrower \-\> usdc\_vault)  
* **Errors:** InvalidState, InvalidReceipt, AlreadyClaimed; token CPI errors
* **Off-chain:** UI shows settlement result

**IX-15 · claim\_surplus**

* **ID and handler:** IX-15, claim\_surplus(). Arguments: none  
* **Implements:** REQ-26, REQ-29  
* **Use cases:** UC-15
* **Signer:** borrower  
* **Accounts:** borrower, loan(mutable), usdc\_vault(mutable), borrower\_usdc\_ata(mutable)  
* **CPIs:** transfer\_checked (collateral\_vault \-\> borrower, borrower \-\> usdc\_vault)  
* **Errors:** Unauthorized, InvalidState, NoSurplus, AlreadyClaimed, ClaimWindowExpired; token CPI errors
* **Off-chain:** UI shows settlement result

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
    pub drawdown\_window: u64,  
    pub bump: u8,  
}

// Created by IX-04  
pub struct LoanRequest {  
    pub borrower: Pubkey,  
    pub collateral\_amount: u64,  
    pub loan\_amount: u64,  
    pub interest\_rate\_bps: u16,  
    pub duration\_slots: u64,  
    pub expiry\_slot: u64,  
    pub status: RequestStatus, // Open, Accepted, Cancelled, Expired  
    pub bump: u8,  
}

pub struct Loan {  
    pub borrower: Pubkey,  
    pub lender: Pubkey,     
    pub collateral\_amount: u64,  
    pub principal: u64,  
    pub interest: u64,  
    pub fee: u64,  
    pub maturity\_slot: u64,  
    pub draw\_deadline: u64,  
    pub state: LoanState, // Accepted,Funded,Active,Repaid,Defaulted,Settled  
    pub sale\_proceeds: u64,  
    pub surplus: u64,  // Remaining funds claimable by borrower after default and sale of collateral   
    pub bump: u8,  
}

### Red-team log

| ID | AI flagged | Decision | Why |
| :---- | :---- | :---- | :---- |
| Accounts | The interest rate is missing from loan origination | Accepted | Added interest\_rate\_bps to the LoanRequest account |
| REQ-27 | Oracle health is undefined | Accepted | The oracle needs to specify the maximum price age to determine freshness, also the decimal prices are missing from the oracle config |

