import { useEffect, useRef, useState } from "react";
import { api, type AiError } from "./api";
import { limit, setLimit, spent } from "./spending";
import { dollars } from "./text";

type Props = { hasKey: boolean; onClose: () => void; onChange: (hasKey: boolean) => void };

export function KeyDialog({ hasKey, onClose, onChange }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [key, setKey] = useState("");
  const before = String(limit() ?? "");
  const [most, setMost] = useState(before);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => dialog.current?.showModal(), []);

  async function save() {
    setBusy(true);
    setError("");
    try {
      if (key.trim()) {
        await api.saveKey(key);
        onChange(true);
      }
      const value = parseFloat(most.replace(",", "."));
      setLimit(value >= 0 ? value : null);
      onClose();
    } catch (e) {
      setError((e as AiError).message ?? String(e));
    }
    setBusy(false);
  }

  async function remove() {
    try {
      await api.deleteKey();
      onChange(false);
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <dialog ref={dialog} onClose={onClose}>
      <h2>Claude API key</h2>
      <p>
        The AI runs on your own Anthropic account, and Anthropic bills you for what you use.
      </p>
      <ol>
        <li>
          Open the <button className="link" onClick={() => api.openPage("keys")}>API keys page</button> and sign up.
        </li>
        <li>Buy credit under Billing. The minimum is $5.</li>
        <li>Click “Create Key” and paste the key below.</li>
      </ol>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          save();
        }}
      >
        <label htmlFor="key">Key</label>
        <input
          id="key"
          type="password"
          autoFocus
          autoComplete="off"
          placeholder="sk-ant-…"
          value={key}
          onChange={(e) => setKey(e.target.value)}
        />
        {error && <p className="error" role="alert">{error}</p>}
        <p className="hint">Stored in Windows Credential Manager. Keep it private.</p>
        {hasKey && (
          <div className="spending">
            <span>Spent this month: {dollars(spent())}</span>
            <label>
              Monthly limit, $
              <input inputMode="decimal" placeholder="none" value={most} onChange={(e) => setMost(e.target.value)} />
            </label>
            <p className="hint">Counted by Kadrigo on this computer. The AI stops before it goes over the limit.</p>
          </div>
        )}
        <div className="actions">
          {hasKey && <button type="button" className="quiet" onClick={remove}>Remove key</button>}
          <button type="button" onClick={onClose}>Close</button>
          <button className="primary" disabled={busy || (!key.trim() && most === before)}>
            {busy ? "Checking…" : "Save"}
          </button>
        </div>
      </form>
    </dialog>
  );
}
