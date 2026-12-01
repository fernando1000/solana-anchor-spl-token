import {
  appendTransactionMessageInstruction,
  compileTransaction,
  createSolanaRpc,
  createTransactionMessage,
  getBase58Decoder,
  getBase64EncodedWireTransaction,
  pipe,
  setTransactionMessageFeePayerSigner,
  setTransactionMessageLifetimeUsingBlockhash,
  signAndSendTransactionMessageWithSigners,
  type Address,
  type Instruction,
  type Signature,
  type TransactionSendingSigner,
} from "@solana/kit";
import {
  fetchMaybeMint,
  fetchMaybeToken,
  findAssociatedTokenPda,
  TOKEN_PROGRAM_ADDRESS,
} from "@solana-program/token";
import {
  findMintPda,
  getBurnTokensInstructionAsync,
  getCreateMintInstructionAsync,
  getMintTokensInstructionAsync,
} from "./generated";

export const RPC_URL = import.meta.env.VITE_RPC_URL ?? "https://api.devnet.solana.com";
export const rpc = createSolanaRpc(RPC_URL);

// Builds a transaction with one instruction and simulates it first: if a program
// would reject it, the wallet never opens. Then the wallet signs and sends it,
// and we wait until the network confirms it.
async function send(signer: TransactionSendingSigner, instruction: Instruction) {
  const { value: blockhash } = await rpc.getLatestBlockhash().send();
  const message = pipe(
    createTransactionMessage({ version: 0 }),
    (m) => setTransactionMessageFeePayerSigner(signer, m),
    (m) => setTransactionMessageLifetimeUsingBlockhash(blockhash, m),
    (m) => appendTransactionMessageInstruction(instruction, m),
  );
  const unsigned = getBase64EncodedWireTransaction(compileTransaction(message));
  const { value: simulation } = await rpc
    .simulateTransaction(unsigned, { encoding: "base64", sigVerify: false })
    .send();
  if (simulation.err) throw new Error(errorMessage(simulation.logs));
  const signature = getBase58Decoder().decode(
    await signAndSendTransactionMessageWithSigners(message),
  ) as Signature;
  for (let i = 0; i < 60; i++) {
    const { value } = await rpc.getSignatureStatuses([signature]).send();
    if (value[0]?.err) throw new Error(JSON.stringify(value[0].err));
    if (value[0]?.confirmationStatus === "confirmed") return signature;
    if (value[0]?.confirmationStatus === "finalized") return signature;
    await new Promise((resolve) => setTimeout(resolve, 500));
  }
  throw new Error(`Transaction not confirmed: ${signature}`);
}

// Our program logs "Error Message: Amount must be greater than zero.",
// and the Token Program logs "Error: insufficient funds".
function errorMessage(logs: readonly string[] | null) {
  const anchor = logs?.find((log) => log.includes("Error Message: "));
  if (anchor) return anchor.split("Error Message: ")[1].replace(/\.$/, "");
  const token = logs?.find((log) => log.startsWith("Program log: Error: "));
  if (token) return token.replace("Program log: Error: ", "").replace(/^./, (c) => c.toUpperCase());
  return "Transaction failed";
}

// The mint lives at the PDA of this wallet, but its data belongs to the Token Program.
export async function loadToken(owner: Address) {
  const [mint] = await findMintPda({ authority: owner });
  const account = await fetchMaybeMint(rpc, mint);
  if (!account.exists) return null;
  const { supply, decimals } = account.data;

  const tokenProgram = TOKEN_PROGRAM_ADDRESS;
  const [ata] = await findAssociatedTokenPda({ owner, mint, tokenProgram });
  const holder = await fetchMaybeToken(rpc, ata);
  const balance = holder.exists ? holder.data.amount : 0n;
  return { mint, supply, decimals, balance };
}

// Base units to text: 1500000 with 6 decimals is "1.5".
export function toUi(amount: bigint, decimals: number) {
  const unit = 10n ** BigInt(decimals);
  const whole = amount / unit;
  const fraction = (amount % unit).toString().padStart(decimals, "0").replace(/0+$/, "");
  return fraction ? `${whole}.${fraction}` : `${whole}`;
}

// Text to base units: "1.5" with 6 decimals is 1500000.
export function fromUi(text: string, decimals: number) {
  const [whole, fraction = ""] = text.trim().split(".");
  if (!/^\d+$/.test(whole) || !/^\d*$/.test(fraction) || fraction.length > decimals) {
    throw new Error(`Use a number with at most ${decimals} decimals`);
  }
  return BigInt(whole + fraction.padEnd(decimals, "0"));
}

export async function createToken(signer: TransactionSendingSigner, decimals: number) {
  return send(signer, await getCreateMintInstructionAsync({ authority: signer, decimals }));
}

export async function mintTokens(
  signer: TransactionSendingSigner,
  recipient: Address,
  text: string,
  decimals: number,
) {
  const amount = fromUi(text, decimals);
  return send(
    signer,
    await getMintTokensInstructionAsync({ authority: signer, recipient, amount }),
  );
}

export async function burnTokens(
  signer: TransactionSendingSigner,
  mint: Address,
  text: string,
  decimals: number,
) {
  const amount = fromUi(text, decimals);
  return send(signer, await getBurnTokensInstructionAsync({ owner: signer, mint, amount }));
}
