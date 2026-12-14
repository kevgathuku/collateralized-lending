//! Pure profile-parser tests (REQ-46): base mint length and the
//! base-or-ImmutableOwner token-account rule. No LiteSVM needed.
use test_swap::{is_base_mint, token_account_extensions_ok, BASE_MINT_LEN, BASE_TOKEN_ACCOUNT_LEN};

fn with_tlv(base_len: usize, entries: &[(u16, &[u8])], trailing: &[u8]) -> Vec<u8> {
    let mut data = vec![0xA5u8; base_len];
    data.push(2); // Token-2022 AccountType::Account precedes the TLV entries.
    for (ty, value) in entries {
        data.extend_from_slice(&ty.to_le_bytes());
        data.extend_from_slice(&(value.len() as u16).to_le_bytes());
        data.extend_from_slice(value);
    }
    data.extend_from_slice(trailing);
    data
}

#[test]
fn req_46_base_mint_has_no_extensions() {
    assert!(is_base_mint(BASE_MINT_LEN));
    assert!(is_base_mint(82));
    assert!(!is_base_mint(81));
    assert!(!is_base_mint(83));
    assert!(!is_base_mint(82 + 16));
}

#[test]
fn req_46_token_account_allows_base_or_immutable_owner_only() {
    // Base account: no extensions.
    assert!(token_account_extensions_ok(&[0u8; BASE_TOKEN_ACCOUNT_LEN]));
    // Exactly one ImmutableOwner extension (4-byte header, no data).
    assert!(token_account_extensions_ok(&with_tlv(
        BASE_TOKEN_ACCOUNT_LEN,
        &[(7, &[])],
        &[]
    )));
    let mut invalid_type = with_tlv(BASE_TOKEN_ACCOUNT_LEN, &[(7, &[])], &[]);
    invalid_type[BASE_TOKEN_ACCOUNT_LEN] = 1;
    assert!(!token_account_extensions_ok(&invalid_type));
    invalid_type.remove(BASE_TOKEN_ACCOUNT_LEN);
    assert!(!token_account_extensions_ok(&invalid_type));
    assert!(!token_account_extensions_ok(&with_tlv(
        BASE_TOKEN_ACCOUNT_LEN,
        &[(7, &[0])],
        &[]
    )));
    assert!(!token_account_extensions_ok(&with_tlv(
        BASE_TOKEN_ACCOUNT_LEN,
        &[(7, &[]), (7, &[])],
        &[]
    )));
    // Too short to hold even a header.
    assert!(!token_account_extensions_ok(
        &[0u8; BASE_TOKEN_ACCOUNT_LEN + 1]
    ));
    assert!(!token_account_extensions_ok(
        &[0u8; BASE_TOKEN_ACCOUNT_LEN - 1]
    ));
    // Any other extension type is rejected (TransferFee = 1 with dummy data).
    assert!(!token_account_extensions_ok(&with_tlv(
        BASE_TOKEN_ACCOUNT_LEN,
        &[(1, &[0u8; 8])],
        &[]
    )));
    // ImmutableOwner plus another extension is rejected.
    assert!(!token_account_extensions_ok(&with_tlv(
        BASE_TOKEN_ACCOUNT_LEN,
        &[(7, &[]), (1, &[0u8; 8])],
        &[]
    )));
    // Truncated header / truncated value are rejected, never panicking.
    assert!(!token_account_extensions_ok(&with_tlv(
        BASE_TOKEN_ACCOUNT_LEN,
        &[],
        &[7, 0]
    )));
    assert!(!token_account_extensions_ok(&{
        let mut d = with_tlv(BASE_TOKEN_ACCOUNT_LEN, &[(1, &[0u8; 8])], &[]);
        d.truncate(d.len() - 3);
        d
    }));
    // Declared length overrunning the buffer is rejected.
    assert!(!token_account_extensions_ok(
        &with_tlv(BASE_TOKEN_ACCOUNT_LEN, &[(7, &[0u8; 64])], &[])[..BASE_TOKEN_ACCOUNT_LEN + 8]
    ));
    // Trailing garbage after a valid extension is rejected.
    assert!(!token_account_extensions_ok(&with_tlv(
        BASE_TOKEN_ACCOUNT_LEN,
        &[(7, &[])],
        &[0xFF, 0xFF, 0xFF, 0xFF]
    )));
}
