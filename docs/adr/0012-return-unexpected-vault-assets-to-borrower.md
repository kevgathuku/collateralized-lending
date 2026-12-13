# Return unexpected vault assets to the borrower after resolution

After cancellation, undrawn refund or full financial settlement, leftover configured vault assets are treated as gifts to the borrower and returned to the borrower's canonical ATAs before closure. Keeping empty-obligation accounts permanently blocked or attempting donor attribution was rejected in favor of deterministic cleanup.

Unsolicited deposits never increase recorded principal, eligible collateral or contractual entitlements. Sell only the recorded collateral quantity; measure liquidation recovery from the USDC balance increase during the sale, excluding pre-existing donations. Outstanding entitlements must be resolved before cleanup can distribute leftover balances.
