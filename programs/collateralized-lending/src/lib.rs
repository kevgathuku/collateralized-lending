pub mod constants;
pub mod error;
pub mod financial;
pub mod instructions;
pub mod lifecycle;
pub mod state;

use anchor_lang::prelude::*;

pub use constants::*;
pub use financial::*;
pub use instructions::*;
pub use state::*;

declare_id!("Dk4rqKtP5ArGcRGHziScEAnoxDwWxYmXMtjV4wusxDNT");

#[program]
pub mod collateralized_lending {
    use super::*;

    pub fn initialize(ctx: Context<Initialize>) -> Result<()> {
        crate::instructions::initialize::handle_initialize(ctx)
    }

    pub fn increment(ctx: Context<Increment>) -> Result<()> {
        crate::instructions::increment::handle_increment(ctx)
    }
}
