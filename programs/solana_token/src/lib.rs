pub mod constants;
pub mod error;
pub mod instructions;

use anchor_lang::prelude::*;

pub use constants::*;
pub use instructions::*;

declare_id!("HRiFB2SS99FxTDcmUA4e7HsFLrF18xWMDcCQfrWsRMuZ");

#[program]
pub mod solana_token {
    use super::*;

    pub fn create_mint(ctx: Context<CreateMint>, decimals: u8) -> Result<()> {
        handle_create_mint(ctx, decimals)
    }

    pub fn mint_tokens(ctx: Context<MintTokens>, amount: u64) -> Result<()> {
        handle_mint_tokens(ctx, amount)
    }

    pub fn burn_tokens(ctx: Context<BurnTokens>, amount: u64) -> Result<()> {
        handle_burn_tokens(ctx, amount)
    }
}
