# RWA Collateralized Lending

Fixed-term loans funded by individual lenders against tokenized collateral.

## Language

**Original lender**:
The party that funded a **Loan** and retains its repayment and recovery entitlement, regardless of receipt possession.
_Avoid_: Current receipt holder, bearer creditor

**Loan**:
An accepted borrowing agreement whose principal is funded by one **Original lender**, with collateral securing the borrower's obligations.

**Receipt**:
A transferable representation of the **Original lender**'s participation in a **Loan**. Transferring or destroying it does not transfer or extinguish the financial entitlement, and its possession is not required for claims or closure.
_Avoid_: Bearer claim

**Lender entitlement**:
The **Original lender**'s right to the recorded repayment or recovery amount from a **Loan**, independently of possession of its **Receipt**.

**Undrawn refund**:
The return of funded principal to the **Original lender** and collateral to the borrower after the drawdown window expires unused, ending both parties' obligations under the **Loan**.

**Maturity**:
The final instant at which the borrower may repay a **Loan**; default becomes eligible strictly afterward.

**Market pause**:
A suspension of new requests, acceptance and funding that preserves drawdown of existing funded commitments, subject to their existing eligibility conditions.

**Market**:
The lending venue that defines the supported collateral and lending assets and governs its **Loans**.

**Loan vault**:
Collateral or lending assets held exclusively for one **Loan**, separate from every other loan's assets.
_Avoid_: Shared pool

**Bootstrap admin**:
The designated party authorized to establish the **Market** before its operating administrator has been recorded.

**Payout account**:
The recipient's canonical token account for the asset being returned or paid under a **Loan**.

**Protocol treasury**:
The destination fixed for a **Market** to receive its allocated protocol fees.

**Rent payer**:
The party that funds the creation of a loan record or **Loan vault** and receives its recoverable rent when that account is closed.

**Mock SPCX**:
A devnet test representation of SPCX used to exercise the **Loan** lifecycle. It is not backed by the underlying asset and does not establish compatibility with actual SPCX issuer controls.

**Mock USDC**:
A devnet payment asset used to fund and settle **Loans** during testing. It represents no real USDC value or redemption right.

**Term interest rate**:
The agreed percentage of principal charged as lender interest for the whole **Loan** duration. It is not an annualized rate and is not reduced by early repayment.
_Avoid_: APR, annual interest rate

**Test price feed**:
A controlled source of collateral prices used to exercise valuation and oracle-health behavior during devnet testing.

**Test swap venue**:
A funded devnet exchange of **Mock SPCX** for **Mock USDC**, used to exercise actual collateral sales and settlement failures.

**Volatility buffer**:
The **Market**'s configured discount applied to quoted collateral value before calculating a **Loan**'s borrowing limit.

**Maximum LTV**:
The **Market**'s maximum ratio of principal to collateral value after the **Volatility buffer** is applied.
_Avoid_: LTV tier

**Accepted terms**:
The exact principal, collateral, interest, fee, duration and repayment obligation confirmed by the borrower for a **Loan**.

**Unexpected vault deposit**:
Configured assets received by a **Loan vault** outside its contractual transfers. These do not increase the parties' loan entitlements and become gifts to the borrower after financial resolution.
