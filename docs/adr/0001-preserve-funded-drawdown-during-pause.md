# Preserve funded commitments during a market pause

A market pause blocks new requests, acceptance and funding, while borrowers may still draw already funded loans before their deadline if collateral and oracle checks pass. Blocking funded drawdown was considered, as recommended by the prior review, but would let a pause prevent performance of an existing funded commitment. The user confirmed this choice during the specification conflict interview.
