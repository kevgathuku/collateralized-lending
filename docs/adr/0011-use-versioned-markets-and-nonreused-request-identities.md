# Use versioned markets and nonreused request identities

Markets have explicit version identifiers, and each market allocates monotonically increasing request identifiers. Each accepted request determines exactly one loan; its vaults, authority and receipt mint derive from that loan. Request identifiers are never reused after cancellation or closure, avoiding reopening an old obligation while keeping address derivation deterministic. A separate loan-ID counter is unnecessary.
