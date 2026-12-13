//! Pure Token-2022 profile checks (spec: no optional mint extensions;
//! collateral token accounts carry base data or ImmutableOwner only).
//!
//! Bounds live in [`crate::constants`]; this module only holds the parsing
//! logic. The Token-2022 TLV region starts right after the 165-byte base
//! account as `type:u16 LE, len:u16 LE, value..` entries.

use crate::constants::*;

/// A mint carries no optional extensions iff it is exactly the base length.
pub fn is_base_mint(data_len: usize) -> bool {
    data_len == BASE_MINT_LEN
}

/// A collateral token account is admissible iff it is base-sized or carries
/// only the ImmutableOwner extension.
pub fn token_account_extensions_ok(data: &[u8]) -> bool {
    if data.len() == BASE_TOKEN_ACCOUNT_LEN {
        return true;
    }
    if data.len() < BASE_TOKEN_ACCOUNT_LEN + TLV_HEADER_LEN {
        return false;
    }
    let mut offset = BASE_TOKEN_ACCOUNT_LEN;
    let mut saw_extension = false;
    while offset < data.len() {
        if data.len() - offset < TLV_HEADER_LEN {
            return false;
        }
        let ext_type = u16::from_le_bytes([data[offset], data[offset + 1]]);
        let ext_len = u16::from_le_bytes([data[offset + 2], data[offset + 3]]) as usize;
        if ext_type != IMMUTABLE_OWNER_TYPE {
            return false;
        }
        saw_extension = true;
        offset = match offset
            .checked_add(TLV_HEADER_LEN)
            .and_then(|o| o.checked_add(ext_len))
        {
            Some(next) if next <= data.len() => next,
            _ => return false,
        };
    }
    saw_extension
}
