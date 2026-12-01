use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token};

use crate::{constants::*, error::TokenError};

#[derive(Accounts)]
#[instruction(decimals: u8)]
pub struct CreateMint<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,
    #[account(
        init,
        payer = authority,
        seeds = [MINT_SEED, authority.key().as_ref()],
        bump,
        mint::decimals = decimals,
        mint::authority = authority,
        mint::freeze_authority = authority,
    )]
    pub mint: Account<'info, Mint>,
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

pub fn handle_create_mint(ctx: Context<CreateMint>, decimals: u8) -> Result<()> {
    require!(decimals <= MAX_DECIMALS, TokenError::TooManyDecimals);

    msg!("Mint created: {}", ctx.accounts.mint.key());
    Ok(())
}
