# Your Own SPL Token on Solana (Anchor + Rust)

An Anchor program that lets every wallet create its own SPL token, mint it to any wallet and burn its own balance. The token data never lives in our program: the mint and every balance are accounts of the **Token Program**, and our program talks to it through **CPI** with **anchor-spl**. Built with **Anchor 1.2.2** and **Rust**, tested with **LiteSVM**, deployed to **devnet**, and used from a small **React + Vite** front end with a **Codama**-generated client and **@solana/kit**.

![Demo: connecting Phantom, creating a token with 6 decimals, minting 1,000 to my wallet and 50 to a second wallet, then burning 250 while the supply and the balance update on devnet](docs/demo.gif)

**Full video tutorial on YouTube (23 min):** https://youtu.be/iMvuZCs386Y

---

## What it does

| Instruction    | What happens on-chain |
|----------------|-----------------------|
| `create_mint`  | Creates a mint account at a PDA derived from the creator's wallet, with the decimals the creator picks (0 to 9). The creator is the mint authority and the freeze authority, and pays the rent deposit. |
| `mint_tokens`  | Mints new tokens to any wallet, through a CPI to the Token Program's `mint_to`. Only the mint authority can do it. The recipient's token account (ATA) is created in the same transaction if it doesn't exist yet, paid by the authority. |
| `burn_tokens`  | Burns tokens from the signer's own token account, through a CPI to `burn`. The supply goes down by the same amount. |

Program ID on devnet: `HRiFB2SS99FxTDcmUA4e7HsFLrF18xWMDcCQfrWsRMuZ`

## How a token works on Solana

There's no "token contract" with a table of balances. A token is a set of accounts owned by the **Token Program**:

- **Mint account:** one per token. It holds the total `supply`, the `decimals`, the `mint_authority` (who can create new tokens) and the `freeze_authority`.
- **Token account:** one per holder of that token. It holds the `mint`, the `owner` wallet and the `amount`.
- **ATA (Associated Token Account):** the standard token account of a wallet for a mint. Its address is a PDA of the Associated Token Program, derived from the wallet, the Token Program and the mint, so every wallet has one known address per token and anyone can find it.

Our program owns none of these accounts. It asks Anchor to create and check them, and calls the Token Program to change them:

```rust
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
```

```rust
#[account(
    init_if_needed,
    payer = authority,
    associated_token::mint = mint,
    associated_token::authority = recipient,
)]
pub recipient_ata: Account<'info, TokenAccount>,
```

```rust
let cpi_accounts = MintTo {
    mint: ctx.accounts.mint.to_account_info(),
    to: ctx.accounts.recipient_ata.to_account_info(),
    authority: ctx.accounts.authority.to_account_info(),
};
let cpi_ctx = CpiContext::new(ctx.accounts.token_program.key(), cpi_accounts);
mint_to(cpi_ctx, amount)
```

- **One token per wallet:** the mint is a PDA from `["mint", creator]`, so the front end can always find it, and a second `create_mint` from the same wallet fails because the account is already in use.
- **`init_if_needed`** is behind the `init-if-needed` feature of `anchor-lang`, because on a regular account it could let someone reinitialize existing data. On an ATA it's safe: the address and the contents are fixed by the wallet and the mint. The video shows the build error you get without the feature.
- **Decimals only move the dot:** the balance on-chain is always an integer in base units. With 6 decimals, 1.5 tokens is `1_500_000`. The front end converts with `BigInt` (`toUi` and `fromUi` in `app/src/token.ts`), so nothing is rounded.

## Security checks

- `mint::authority = authority` and the `seeds` constraint on `mint_tokens`: only the wallet that created the mint can mint more of it. Another wallet fails with `ConstraintSeeds`.
- `associated_token::authority = owner` on `burn_tokens`: a wallet can only burn from its own token account. Passing someone else's ATA fails with `ConstraintTokenOwner`.
- The Token Program refuses to burn more than the balance ("insufficient funds").
- Custom errors with `require!`: more than 9 decimals (`TooManyDecimals`) and an amount of zero (`ZeroAmount`).

## Tests (LiteSVM, in Rust)

The tests run the compiled program inside a fast in-process Solana runtime, which already ships the Token Program and the Associated Token Program, with two wallets, Alice and Bob:

- `create_mint_and_burn_a_token`: the full happy path. Alice creates a mint with 6 decimals, mints to herself and to Bob (whose ATA doesn't exist before), burns 250, and the supply always equals the sum of the balances
- `bob_cannot_mint_on_alices_mint`
- `ten_decimals_fails`
- `minting_zero_fails`
- `bob_cannot_burn_more_than_he_has`
- `bob_cannot_burn_from_alices_account`
- `one_token_per_wallet`: a second `create_mint` from Alice fails, and the first mint keeps its decimals

## Project structure

```
programs/solana_token/
  src/
    lib.rs                    # program entry point and instructions
    constants.rs              # MINT_SEED, MAX_DECIMALS
    error.rs                  # custom errors
    instructions/             # create_mint, mint_tokens, burn_tokens
  tests/test_solana_token.rs  # LiteSVM tests
app/                          # React + Vite front end
  src/generated/              # client generated from the IDL with Codama
  src/token.ts                # RPC calls, transactions with @solana/kit, decimals helpers
  src/TokenCard.tsx           # the UI: token address, decimals, supply, balance, mint and burn
  src/wallet.tsx              # Wallet Standard connect button (Phantom and others)
```

## Running it

### Requirements

- Rust (the toolchain is pinned in `rust-toolchain.toml`)
- Solana CLI 3.x (Agave) and Anchor CLI 1.2.2 (via `avm`)
- Node.js 24 and npm
- A wallet such as Phantom, set to devnet

### Program

```bash
anchor build
cargo test           # runs the LiteSVM tests
```

The cluster in `Anchor.toml` is set to devnet, so a plain `anchor test` deploys to devnet before testing. Use `cargo test`, or `anchor test --skip-deploy`.

To deploy your own copy, use your own program ID:

```bash
anchor keys sync         # writes your program keypair's address into lib.rs and Anchor.toml
anchor build --arch v2   # devnet doesn't run SBPF v3 yet
solana airdrop 2 --url devnet
anchor deploy            # the cluster is set to devnet in Anchor.toml
```

### Front end

```bash
cd app
npm install
npx codama run js    # regenerates the client from target/idl/solana_token.json
npm run dev
```

Open the local URL, connect your wallet on devnet, and create your token. The RPC endpoint defaults to `https://api.devnet.solana.com` and can be changed with `VITE_RPC_URL`. The token shows up in Phantom without a name or logo: that's token metadata, covered in the next video.

---

Made by Fernando Santos · [YouTube tutorial](https://youtu.be/iMvuZCs386Y) · [LinkedIn](https://www.linkedin.com/in/fernando-blockchain)
