use {
    anchor_lang::{
        error::ErrorCode, prelude::Pubkey, solana_program::instruction::Instruction,
        system_program, AccountDeserialize, InstructionData, ToAccountMetas,
    },
    anchor_spl::{
        associated_token,
        token::{self, Mint, TokenAccount},
    },
    litesvm::{types::TransactionResult, LiteSVM},
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_token::{accounts, error::TokenError, instruction, MINT_SEED},
    solana_transaction::versioned::VersionedTransaction,
};

const ONE_SOL: u64 = 1_000_000_000;

// A fresh runtime with our program loaded, and two funded wallets: Alice and Bob.
// LiteSVM already ships the Token Program and the Associated Token Program.
fn setup() -> (LiteSVM, Keypair, Keypair) {
    let mut svm = LiteSVM::new();
    let program = include_bytes!(concat!(
        env!("CARGO_TARGET_TMPDIR"),
        "/../deploy/solana_token.so"
    ));
    svm.add_program(solana_token::id(), program).unwrap();
    let alice = Keypair::new();
    let bob = Keypair::new();
    svm.airdrop(&alice.pubkey(), 10 * ONE_SOL).unwrap();
    svm.airdrop(&bob.pubkey(), 10 * ONE_SOL).unwrap();
    (svm, alice, bob)
}

// Same seeds as the program.
fn mint_pda(authority: &Pubkey) -> Pubkey {
    let seeds: &[&[u8]] = &[MINT_SEED, authority.as_ref()];
    Pubkey::find_program_address(seeds, &solana_token::id()).0
}

// The ATA is a PDA of the Associated Token Program: wallet, Token Program, mint.
fn ata(owner: &Pubkey, mint: &Pubkey) -> Pubkey {
    let seeds: &[&[u8]] = &[owner.as_ref(), token::ID.as_ref(), mint.as_ref()];
    Pubkey::find_program_address(seeds, &associated_token::ID).0
}

fn send(
    svm: &mut LiteSVM,
    signer: &Keypair,
    data: impl InstructionData,
    accounts: impl ToAccountMetas,
) -> TransactionResult {
    let ix = Instruction::new_with_bytes(
        solana_token::id(),
        &data.data(),
        accounts.to_account_metas(None),
    );
    svm.expire_blockhash();
    let blockhash = svm.latest_blockhash();
    let msg = Message::new_with_blockhash(&[ix], Some(&signer.pubkey()), &blockhash);
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[signer]).unwrap();
    svm.send_transaction(tx)
}

fn create_mint(svm: &mut LiteSVM, authority: &Keypair, decimals: u8) -> TransactionResult {
    let accounts = accounts::CreateMint {
        authority: authority.pubkey(),
        mint: mint_pda(&authority.pubkey()),
        token_program: token::ID,
        system_program: system_program::ID,
    };
    let data = instruction::CreateMint { decimals };
    send(svm, authority, data, accounts)
}

fn mint_tokens(
    svm: &mut LiteSVM,
    authority: &Keypair,
    mint: &Pubkey,
    recipient: &Pubkey,
    amount: u64,
) -> TransactionResult {
    let accounts = accounts::MintTokens {
        authority: authority.pubkey(),
        mint: *mint,
        recipient: *recipient,
        recipient_ata: ata(recipient, mint),
        token_program: token::ID,
        associated_token_program: associated_token::ID,
        system_program: system_program::ID,
    };
    send(svm, authority, instruction::MintTokens { amount }, accounts)
}

fn burn_tokens(
    svm: &mut LiteSVM,
    owner: &Keypair,
    mint: &Pubkey,
    amount: u64,
) -> TransactionResult {
    let accounts = accounts::BurnTokens {
        owner: owner.pubkey(),
        mint: *mint,
        owner_ata: ata(&owner.pubkey(), mint),
        token_program: token::ID,
    };
    send(svm, owner, instruction::BurnTokens { amount }, accounts)
}

fn fetch<T: AccountDeserialize>(svm: &LiteSVM, address: &Pubkey) -> T {
    let account = svm.get_account(address).unwrap();
    T::try_deserialize(&mut account.data.as_slice()).unwrap()
}

// The total supply, read from the mint account.
fn supply(svm: &LiteSVM, mint: &Pubkey) -> u64 {
    fetch::<Mint>(svm, mint).supply
}

// The balance, read from a token account.
fn balance(svm: &LiteSVM, token_account: &Pubkey) -> u64 {
    fetch::<TokenAccount>(svm, token_account).amount
}

fn assert_error(result: TransactionResult, error: impl Into<u32>) {
    let logs = result.unwrap_err().meta.logs.join("\n");
    let number = format!("Error Number: {}.", error.into());
    assert!(logs.contains(&number), "expected {number}\n{logs}");
}

fn assert_logs_contain(result: TransactionResult, text: &str) {
    let logs = result.unwrap_err().meta.logs.join("\n");
    assert!(logs.contains(text), "expected {text:?}\n{logs}");
}

// With 6 decimals, one token is 10^6 base units.
const ONE_TOKEN: u64 = 10u64.pow(6);

#[test]
fn create_mint_and_burn_a_token() {
    let (mut svm, alice, bob) = setup();
    let mint = mint_pda(&alice.pubkey());

    create_mint(&mut svm, &alice, 6).unwrap();
    let state: Mint = fetch(&svm, &mint);
    assert_eq!(state.decimals, 6);
    assert_eq!(state.mint_authority, Some(alice.pubkey()).into());
    assert_eq!(state.supply, 0);

    mint_tokens(&mut svm, &alice, &mint, &alice.pubkey(), 1_000 * ONE_TOKEN).unwrap();
    let alice_ata = ata(&alice.pubkey(), &mint);
    assert_eq!(supply(&svm, &mint), 1_000 * ONE_TOKEN);
    assert_eq!(balance(&svm, &alice_ata), 1_000 * ONE_TOKEN);

    let bob_ata = ata(&bob.pubkey(), &mint);
    assert!(svm.get_account(&bob_ata).is_none());
    mint_tokens(&mut svm, &alice, &mint, &bob.pubkey(), 50 * ONE_TOKEN).unwrap();
    let account: TokenAccount = fetch(&svm, &bob_ata);
    assert_eq!(account.owner, bob.pubkey());
    assert_eq!(account.amount, 50 * ONE_TOKEN);

    burn_tokens(&mut svm, &alice, &mint, 250 * ONE_TOKEN).unwrap();
    assert_eq!(balance(&svm, &alice_ata), 750 * ONE_TOKEN);
    assert_eq!(supply(&svm, &mint), 800 * ONE_TOKEN);
    let holders = balance(&svm, &alice_ata) + balance(&svm, &bob_ata);
    assert_eq!(supply(&svm, &mint), holders);
}

#[test]
fn bob_cannot_mint_on_alices_mint() {
    let (mut svm, alice, bob) = setup();
    let mint = mint_pda(&alice.pubkey());
    create_mint(&mut svm, &alice, 6).unwrap();

    let result = mint_tokens(&mut svm, &bob, &mint, &bob.pubkey(), 1_000 * ONE_TOKEN);

    assert_error(result, ErrorCode::ConstraintSeeds);
    assert_eq!(supply(&svm, &mint), 0);
}

#[test]
fn ten_decimals_fails() {
    let (mut svm, alice, _) = setup();

    let result = create_mint(&mut svm, &alice, 10);

    assert_error(result, TokenError::TooManyDecimals);
    assert!(svm.get_account(&mint_pda(&alice.pubkey())).is_none());
}

#[test]
fn minting_zero_fails() {
    let (mut svm, alice, _) = setup();
    let mint = mint_pda(&alice.pubkey());
    create_mint(&mut svm, &alice, 6).unwrap();

    let result = mint_tokens(&mut svm, &alice, &mint, &alice.pubkey(), 0);

    assert_error(result, TokenError::ZeroAmount);
    assert_eq!(supply(&svm, &mint), 0);
}

#[test]
fn bob_cannot_burn_more_than_he_has() {
    let (mut svm, alice, bob) = setup();
    let mint = mint_pda(&alice.pubkey());
    create_mint(&mut svm, &alice, 6).unwrap();
    mint_tokens(&mut svm, &alice, &mint, &bob.pubkey(), 50 * ONE_TOKEN).unwrap();

    let result = burn_tokens(&mut svm, &bob, &mint, 51 * ONE_TOKEN);

    assert_logs_contain(result, "insufficient funds");
    assert_eq!(supply(&svm, &mint), 50 * ONE_TOKEN);
    assert_eq!(balance(&svm, &ata(&bob.pubkey(), &mint)), 50 * ONE_TOKEN);
}

#[test]
fn bob_cannot_burn_from_alices_account() {
    let (mut svm, alice, bob) = setup();
    let mint = mint_pda(&alice.pubkey());
    create_mint(&mut svm, &alice, 6).unwrap();
    mint_tokens(&mut svm, &alice, &mint, &alice.pubkey(), 1_000 * ONE_TOKEN).unwrap();
    let alice_ata = ata(&alice.pubkey(), &mint);

    let accounts = accounts::BurnTokens {
        owner: bob.pubkey(),
        mint,
        owner_ata: alice_ata,
        token_program: token::ID,
    };
    let data = instruction::BurnTokens { amount: ONE_TOKEN };
    let result = send(&mut svm, &bob, data, accounts);

    assert_error(result, ErrorCode::ConstraintTokenOwner);
    assert_eq!(supply(&svm, &mint), 1_000 * ONE_TOKEN);
    assert_eq!(balance(&svm, &alice_ata), 1_000 * ONE_TOKEN);
}

#[test]
fn one_token_per_wallet() {
    let (mut svm, alice, _) = setup();
    let mint = mint_pda(&alice.pubkey());
    create_mint(&mut svm, &alice, 6).unwrap();

    let result = create_mint(&mut svm, &alice, 9);

    assert_logs_contain(result, "already in use");
    assert_eq!(fetch::<Mint>(&svm, &mint).decimals, 6);
}
