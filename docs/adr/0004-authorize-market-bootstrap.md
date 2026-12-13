# Authorize market initialization before an admin exists

Market initialization requires the bootstrap admin whose public key is fixed in the deployment configuration, and reinitialization is prohibited. Allowing the first signer to become admin would let an unrelated wallet capture the canonical market before the intended operator initializes it. The deployment must enforce the configured identity on-chain, not merely in its client or deployment script.
