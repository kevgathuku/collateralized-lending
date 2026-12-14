//! Pure Token-2022 profile checks (spec: no optional mint extensions;
//! collateral token accounts carry base data or ImmutableOwner only).
//!
//! Token-2022 extended accounts store an account-type byte before the
//! TLV entries. ImmutableOwner is encoded as a header with zero length.

use crate::constants::*;

/// A mint carries no optional extensions iff it is exactly the base length.
pub fn is_base_mint(data_len: usize) -> bool {
    data_len == BASE_MINT_LEN
}

/// A collateral token account is admissible iff it is base-sized or carries
/// only the ImmutableOwner extension.
pub fn token_account_extensions_ok(data: &[u8]) -> bool {
    data.len() == BASE_TOKEN_ACCOUNT_LEN || has_immutable_owner(data)
}

pub fn has_immutable_owner(data: &[u8]) -> bool {
    data.len() == BASE_TOKEN_ACCOUNT_LEN + 1 + TLV_HEADER_LEN
        && data[BASE_TOKEN_ACCOUNT_LEN] == ACCOUNT_TYPE_ACCOUNT
        && data[BASE_TOKEN_ACCOUNT_LEN + 1..] == [IMMUTABLE_OWNER_TYPE as u8, 0, 0, 0]
}
