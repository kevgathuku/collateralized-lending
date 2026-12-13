use anchor_lang::prelude::*;

/// TestVenue: exact spec field order and schema. Allocated account size is
/// 317 bytes including the Anchor discriminator.
#[account]
#[derive(InitSpace)]
pub struct TestVenue {
    pub schema_version: u8,
    pub venue_id: u64,
    pub operator: Pubkey,
    pub collateral_mint: Pubkey,
    pub usdc_mint: Pubkey,
    pub collateral_token_program: Pubkey,
    pub usdc_token_program: Pubkey,
    pub authority: Pubkey,
    pub collateral_reserve: Pubkey,
    pub usdc_reserve: Pubkey,
    pub rent_payer: Pubkey,
    pub price_units: u64,
    pub bump: u8,
    pub authority_bump: u8,
    pub collateral_reserve_bump: u8,
    pub usdc_reserve_bump: u8,
}
