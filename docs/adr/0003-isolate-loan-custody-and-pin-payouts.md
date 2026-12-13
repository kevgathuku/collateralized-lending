# Isolate loan custody and pin payout destinations

Each loan has separate collateral and USDC vaults and a separate program-controlled authority derived from its identity. Every movement validates the loan, market, mint and authority relationship; no administrative withdrawal override is provided. Shared custody was rejected to keep each loan's assets isolated and prevent cross-loan account substitution.

Payouts use the recorded recipient's canonical associated token account for the configured mint and token program. Arbitrary owner-matching accounts were considered, but canonical destinations reduce account-selection ambiguity and keep borrower-only or lender-only refunds independent of the other party's destination choices.

The acting signer pays required creation rent, including missing payout ATAs; there is no separate sponsor mechanism in this version. Record rent payers for program-controlled records and vaults and return their rent to those payers during authorized closure. Recipient-owned ATAs follow their normal ownership rules: funding another party's ATA does not give its payer a right to reclaim its rent. This avoids requiring the other party's signature to complete a refund.
