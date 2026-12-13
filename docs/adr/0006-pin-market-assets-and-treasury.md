# Pin market assets and treasury at initialization

Initialization fixes collateral and lending mint identities, their token program identities, and the treasury wallet. Every fee transfer validates the treasury's canonical USDC ATA. Asset substitution and treasury rotation were considered but excluded from this version so administrative changes cannot redirect existing loan assets or fee destinations; changing these identities requires a new market.

The intended mainnet SPCX reference mint is `SPCXxcqXj6e5dJDVNovHN8744zkbhM2bYudU45BimGb`, with six decimals under Token-2022. The initial devnet demonstration uses a clearly labeled Mock SPCX Token-2022 mint with six decimals and ordinary transfer behavior. That mint is a lifecycle test representative, not proof of compatibility with mainnet SPCX extensions or issuer controls. No devnet mint address has been selected or created by this decision.
