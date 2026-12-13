# Bind acceptance to exact terms and check LTV before funding

Acceptance recomputes the quote using the current valid price and configuration, compares exact principal, collateral, interest, fee, duration and total repayment against the borrower's submitted expectations, and stores the accepted terms on the loan. Different terms require renewed borrower confirmation. A separate stored quote account or independent quote expiry was considered unnecessary: oracle freshness controls acceptance and the accepted offer has its own funding deadline.

Check LTV at acceptance and funding. Once funded, drawdown requires the agreed collateral quantity to remain secured and the oracle to be fresh, but does not reprice the agreement or apply another LTV gate. Rechecking LTV at drawdown was rejected to preserve the funded commitment when price changes before withdrawal. The agreement is never silently resized.
