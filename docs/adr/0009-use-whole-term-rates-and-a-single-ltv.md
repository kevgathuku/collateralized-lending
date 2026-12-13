# Use whole-term interest and a single LTV limit

Borrower-proposed interest is a percentage of principal for the whole agreed duration, charged in full even on early repayment. The protocol fee is also a percentage of principal, calculated once at acceptance and collected on repayment or according to the agreed default waterfall; an undrawn refund incurs neither interest nor fee. Annualized interest was considered but excluded from this testing version to avoid day-count and annualization conventions.

Use one market-wide maximum LTV in basis points, retaining the separate volatility buffer. Unexplained LTV tiers were rejected because the initial version has one collateral asset and needs no tier-assignment model.

## Arithmetic

Use checked integer arithmetic and round fractional results down to the smallest token unit. Interest is `floor(principal * term_rate_bps / 10_000)` and the principal-based protocol fee uses the same formula. No floating-point arithmetic or duration annualization is used. Collateral valuation applies price, volatility buffer and LTV in that order, flooring each stage.

## Initial configurable devnet limits

| Parameter | Default |
| --- | --- |
| Loan duration | 60 seconds through 7 days inclusive |
| Principal | 1 through 10,000 Mock USDC inclusive |
| Maximum collateral per loan | 1,000,000 Mock SPCX |
| Maximum term interest rate | 10,000 bps |
| Maximum protocol fee | 1,000 bps |
| Initial protocol fee | 50 bps |
| Initial maximum LTV | 5,000 bps |
| Initial volatility buffer | 1,000 bps |

The seven-day funding window and 24-hour drawdown window remain unchanged. These limits support short devnet test loans and are not an assessment of suitable lending terms for real assets.

## Configuration changes

Only the current fee rate, maximum LTV, volatility buffer and pause state may change within a market. Other limits and timing settings are fixed at initialization. A fee change affects newly accepted offers only; already accepted principal, interest, fee and duration remain immutable. Funding uses the current LTV and buffer as eligibility checks without resizing or repricing the accepted agreement. Funded loans keep their agreed terms.
