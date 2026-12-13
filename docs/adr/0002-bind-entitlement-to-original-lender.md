# Bind loan entitlement to the original lender

The original funding lender retains the loan's repayment and default-recovery entitlement even if its receipt is transferred or destroyed. Bearer receipt ownership was considered, but secondary trading is outside this version's scope and the user chose original-lender binding for simplicity. Claims require the original lender's signature and an unclaimed entitlement recorded on the loan; receipt possession and burning are optional for payout and account closure. Any surviving receipt has no financial rights after the loan entitlement is resolved.

Either the borrower or the original lender may trigger an undrawn refund after its deadline without the other signing. The refund atomically returns principal to the original lender, collateral to the borrower, and extinguishes the loan entitlement. Requiring a receipt burn was rejected because lender noncooperation or receipt destruction could otherwise strand collateral and principal.

Receipts remain ordinary transferable tokens, but transfers convey no repayment or recovery entitlement; the product provides no receipt trading feature. Custom transfer restrictions were rejected as unnecessary for a receipt that does not authorize claims.

When liquidation allocates zero lender recovery, resolve that monetary entitlement automatically and record the loss, without requiring the lender's signature or a receipt burn. This prevents an absent lender from blocking cleanup when no lender funds remain; all other claim and vault closure conditions still apply.
