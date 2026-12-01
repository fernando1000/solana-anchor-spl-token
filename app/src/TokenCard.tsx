import { useCallback, useEffect, useState } from "react";
import type { Address, Signature } from "@solana/kit";
import { useWalletAccountTransactionSendingSigner } from "@solana/react";
import type { UiWalletAccount } from "@wallet-standard/react";
import { burnTokens, createToken, loadToken, mintTokens, toUi } from "./token";

type Loaded = Awaited<ReturnType<typeof loadToken>>;

const explorer = (address: string) =>
  `https://explorer.solana.com/address/${address}?cluster=devnet`;

export function TokenCard({ account }: { account: UiWalletAccount }) {
  const signer = useWalletAccountTransactionSendingSigner(account, "solana:devnet");
  const owner = account.address as Address;

  const [token, setToken] = useState<Loaded | undefined>(undefined);
  const [decimals, setDecimals] = useState("6");
  const [recipient, setRecipient] = useState("");
  const [mintAmount, setMintAmount] = useState("");
  const [burnAmount, setBurnAmount] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const refresh = useCallback(async () => setToken(await loadToken(owner)), [owner]);

  useEffect(() => {
    refresh().catch((e) => setError(String(e)));
  }, [refresh]);

  async function run(action: () => Promise<Signature>) {
    setBusy(true);
    setError(null);
    try {
      await action();
      await refresh();
      return true;
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      return false;
    } finally {
      setBusy(false);
    }
  }

  const errorLine = error && <p className="error">{error}</p>;

  if (token === undefined) return <p className="hint">Loading…</p>;

  if (token === null) {
    return (
      <form
        className="card stack"
        onSubmit={(e) => {
          e.preventDefault();
          run(() => createToken(signer, Number(decimals)));
        }}
      >
        <h2 className="label">Create your token</h2>
        <label className="field">
          Decimals
          <input
            type="number"
            min={0}
            value={decimals}
            onChange={(e) => setDecimals(e.target.value)}
          />
        </label>
        <button className="primary" disabled={busy || decimals === ""}>
          Create token
        </button>
        {errorLine}
      </form>
    );
  }

  return (
    <section className="card stack">
      <div>
        <h2 className="label">Your token</h2>
        <a className="mint" href={explorer(token.mint)} target="_blank" rel="noreferrer">
          {token.mint}
        </a>
      </div>

      <dl className="numbers">
        <div>
          <dt>Decimals</dt>
          <dd>{token.decimals}</dd>
        </div>
        <div>
          <dt>Supply</dt>
          <dd>{toUi(token.supply, token.decimals)}</dd>
        </div>
        <div>
          <dt>Your balance</dt>
          <dd>{toUi(token.balance, token.decimals)}</dd>
        </div>
      </dl>

      <form
        className="row"
        onSubmit={async (e) => {
          e.preventDefault();
          const to = recipient.trim() as Address;
          if (await run(() => mintTokens(signer, to, mintAmount, token.decimals))) {
            setMintAmount("");
          }
        }}
      >
        <input
          className="wide"
          placeholder="Mint to (wallet address)"
          value={recipient}
          onChange={(e) => setRecipient(e.target.value)}
        />
        <button type="button" onClick={() => setRecipient(owner)}>
          me
        </button>
        <input
          placeholder="Amount"
          value={mintAmount}
          onChange={(e) => setMintAmount(e.target.value)}
        />
        <button className="primary" disabled={busy || !recipient.trim() || !mintAmount.trim()}>
          Mint
        </button>
      </form>

      <form
        className="row"
        onSubmit={async (e) => {
          e.preventDefault();
          if (await run(() => burnTokens(signer, token.mint, burnAmount, token.decimals))) {
            setBurnAmount("");
          }
        }}
      >
        <input
          placeholder="Amount to burn"
          value={burnAmount}
          onChange={(e) => setBurnAmount(e.target.value)}
        />
        <button disabled={busy || !burnAmount.trim()}>Burn</button>
      </form>

      {errorLine}
    </section>
  );
}
