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
