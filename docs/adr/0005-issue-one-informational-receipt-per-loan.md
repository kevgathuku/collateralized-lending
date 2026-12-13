# Give each loan a distinct informational receipt

Each funded loan atomically issues exactly one receipt with zero decimals using its own mint, and further issuance is disabled. A shared receipt mint was considered, but distinct mints identify each loan without introducing fungible participation shares or duplicate issuance. Receipts remain transferable and burnable representations; ownership does not confer financial entitlement and surviving receipts cannot block settlement or closure.
