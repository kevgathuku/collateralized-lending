# Use controlled assets and integrations for devnet testing

The initial test deployment uses six-decimal Mock SPCX under Token-2022 and six-decimal Mock USDC under classic SPL Token. An authenticated on-chain test price feed is updated only by a configured publisher. A dedicated pinned test swap program holds funded test reserves and exchanges actual mock tokens through CPI at deterministic prices; liquidation measures the tokens actually received and failed sales roll back.

Production price feeds, externally supplied devnet USDC and Jupiter were considered but deferred to make funding, prices, insufficient recovery and failure cases reproducible. These test integrations do not establish mainnet SPCX compatibility or real-market execution quality.

## Test price feed

Only the configured publisher may submit observations; the program assigns publication time from the chain clock. Price is six-decimal Mock USDC per whole Mock SPCX, must be positive and at most 1,000,000 Mock USDC, and is fresh through an age of 300 seconds inclusive. Reported confidence must be no greater than 100 bps of price. Reject wrong feed/publisher and future timestamps; a failed update leaves the previous observation unchanged. Evaluate freshness when an observation is used, not solely when it is published.

There is no executable-liquidity underwriting in initial quotes. Value collateral from this feed, apply the volatility buffer, then LTV, rounding down at each step. Reject principal above that result or the market cap; do not resize the request. Lender funding and test venue reserve availability are separate checks.

## Mock asset controls

Both mock assets retain a designated test operator's mint authority for repeatable test funding, with no freeze authority. Mock SPCX has no optional mint extensions; its ATAs may have the normal immutable-owner extension. Transfer fees, hooks, permanent delegates, pausing and confidential transfers are excluded from this profile. Informational receipts use separate classic SPL mints and retain their previously approved one-token issuance and mint-authority revocation rules.

## Executable swap venue

The test venue owns separate reserves funded by the test operator. It exchanges the recorded collateral quantity for `floor(collateral_units * venue_price_units / 1_000_000)` Mock USDC base units. Its configured price may differ from the oracle to exercise unsuccessful sales and insufficient recovery. Prices range from zero through 1,000,000 Mock USDC per whole Mock SPCX; insufficient reserves fail atomically. These reserves are venue inventory, not pooled lender funding.

The lending program independently enforces `max(caller_minimum, floor(current_unbuffered_oracle_value * 9_500 / 10_000))`. A sale requires a fresh valid oracle, and no stale-price fallback or administrative bypass exists initially. Failed sales remain retryable; repayment, refunds and claims are oracle-independent. Actual sale recovery is the loan USDC vault's balance increase during the sale, excluding pre-existing donations.

## Initial operator profile

One designated devnet operator initially fills bootstrap, administration, oracle publishing, mock issuance, venue configuration and treasury roles. Role checks remain explicit even when their initial public keys match. Initialize oracle and venue prices to 125 Mock USDC per Mock SPCX and reported confidence uncertainty to zero. Oracle feed/publisher, swap program/venue configuration and operator-role identities are pinned at market initialization without rotation in this version. Prices and venue inventory may change through their authorized operations; replacing an identity requires a new market/deployment profile.

## Changed collateral profiles

Acceptance, funding and drawdown reject a collateral mint whose authorities or extensions no longer match the approved mock profile. Existing cancellation, refund, repayment and liquidation may still recover collateral when the pinned mint/program, vault authority and exact token movements can be enforced. A mint-authority change alone must not block a possible collateral return. No additional extension support or bypass is introduced: an incompatible or failed transfer rolls back the complete action. USDC-only claims remain available independently of the collateral profile and oracle health.
