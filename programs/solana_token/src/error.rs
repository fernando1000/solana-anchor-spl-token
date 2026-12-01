use anchor_lang::prelude::*;

#[error_code]
pub enum TokenError {
    #[msg("A token can have at most 9 decimals")]
    TooManyDecimals,
    #[msg("Amount must be greater than zero")]
    ZeroAmount,
}
