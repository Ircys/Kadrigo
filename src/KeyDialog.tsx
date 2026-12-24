import { useEffect, useRef, useState } from "react";
import { api, type AiError } from "./api";
import { MAKERS, NAMES, type Chosen, type Maker } from "./makers";
import { limit, setLimit, spent } from "./spending";
import { dollars } from "./text";
import { useModal } from "./modal";

type Props = { chosen: Chosen; onClose: () => void; onChange: (chosen: Chosen) => void };

/** Whose AI to use, with the key for it or the local model, and the monthly limit. */
export function KeyDialog({ chosen, onClose, onChange }: Props) {
  const dialog = useModal();
  const [maker, setMaker] = useState<Maker>(chosen.maker);
  const [hasKey, setHasKey] = useState(false);
  const [key, setKey] = useState("");
  const [models, setModels] = useState<string[] | null>(null);
  const [model, setModel] = useState(chosen.model);
  const before = String(limit() ?? "");
  const [most, setMost] = useState(before);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const local = maker === "local";
  const { name } = NAMES[maker];

  // An answer about models can come after the user has already moved on to another AI.
  const shown = useRef(maker);

  useEffect(() => {
    shown.current = maker;
    let current = true;
    setHasKey(false);
    setKey("");
    setError("");
    if (local) findModels();
    else api.hasKey(maker).then((has) => current && setHasKey(has));
    return () => {
      current = false;
    };
  }, [maker]);

  async function findModels() {
    setModels(null);
    setError("");
    try {
      const found = await api.localModels();
      if (shown.current !== "local") return;
      setModels(found);
      setModel((now) => (found.includes(now) ? now : (found[0] ?? "")));
    } catch (e) {
      if (shown.current !== "local") return;
      setModels([]);
      setError((e as AiError).message ?? String(e));
    }
  }

  async function save() {
    setBusy(true);
    setError("");
    try {
      if (!local && key.trim()) await api.saveKey(maker, key);
      const value = parseFloat(most.replace(",", "."));
      setLimit(value >= 0 ? value : null);
      onChange({ maker, model: local ? model : "" });
      onClose();
    } catch (e) {
      setError((e as AiError).message ?? String(e));
    }
    setBusy(false);
  }

  async function remove() {
    try {
      await api.deleteKey(maker);
      setHasKey(false);
      if (maker === chosen.maker) onChange(chosen);
    } catch (e) {
      setError(String(e));
    }
  }

  const changed = maker !== chosen.maker || most !== before || (local && model !== chosen.model);
  const complete = local ? !!models?.includes(model) : !!key.trim() || (hasKey && changed);

  return (
    <dialog ref={dialog} onClose={onClose}>
      <h2>AI</h2>
      <fieldset className="segments" disabled={busy} aria-label="Whose AI">
        {MAKERS.map((id) => (
          <label key={id}>
            <input type="radio" name="maker" checked={maker === id} onChange={() => setMaker(id)} /> {NAMES[id].name}
          </label>
        ))}
      </fieldset>
      <Steps maker={maker} />
      <form
        onSubmit={(e) => {
          e.preventDefault();
          save();
        }}
      >
        {local ? (
          <>
            <label htmlFor="model">Model</label>
            <div className="model">
              <select id="model" value={model} disabled={!models?.length} onChange={(e) => setModel(e.target.value)}>
                {models?.length ? models.map((id) => <option key={id}>{id}</option>) : <option value={model}>{models ? "None found" : "Looking…"}</option>}
              </select>
              <button type="button" disabled={!models} onClick={findModels}>Look again</button>
            </div>
          </>
        ) : (
          <>
            <label htmlFor="key">{name} API key</label>
            <input
              id="key"
              type="password"
              data-first
              autoComplete="off"
              placeholder={hasKey ? "Saved. Paste another one to replace it" : "Paste the key"}
              value={key}
              onChange={(e) => setKey(e.target.value)}
            />
          </>
        )}
        {error && <p className="error" role="alert">{error}</p>}
        {!local && <p className="hint">Stored in Windows Credential Manager. Keep it private.</p>}
        {!local && hasKey && (
          <div className="spending">
            <span>Spent this month: {dollars(spent())}</span>
            <label>
              Monthly limit, $
              <input inputMode="decimal" placeholder="none" value={most} onChange={(e) => setMost(e.target.value)} />
            </label>
            <p className="hint">For all paid AI together, counted by Kadrigo on this computer. The AI stops before it goes over the limit.</p>
          </div>
        )}
        <div className="actions">
          {!local && hasKey && <button type="button" className="quiet" onClick={remove}>Remove key</button>}
          <button type="button" onClick={onClose}>Close</button>
          <button className="primary" disabled={busy || !complete}>
            {busy ? "Checking…" : maker === chosen.maker ? "Save" : `Use ${local ? "this model" : name}`}
          </button>
        </div>
      </form>
    </dialog>
  );
}

/** How to get there. */
function Steps({ maker }: { maker: Maker }) {
  const { name, company } = NAMES[maker];
  const page = (label: string) => <button type="button" className="link" onClick={() => api.openPage({ keys: maker })}>{label}</button>;
  if (maker === "local")
    return (
      <>
        <p>The AI runs on this computer. It is free, and your files stay here. The texts are simpler and need more corrections than those from a paid AI.</p>
        <ol>
          <li>Install {page("Ollama")} and start it.</li>
          <li>
            Download a model that can see pictures. In the Terminal type <code>ollama pull gemma3:4b</code>, which takes 3.3 GB.
          </li>
          <li>Choose the model below.</li>
        </ol>
        <p className="hint">Without a good graphics card one file can take several minutes. Check for brands needs a paid AI.</p>
      </>
    );
  return (
    <>
      <p>The AI runs on your own {company} account, and {company} bills you for what you use.</p>
      <ol>
        <li>Open the {page("API keys page")} and sign in.</li>
        {maker === "claude" && <li>Buy credit under Billing. The minimum is $5.</li>}
        {maker === "openai" && <li>Add credit under Billing. A ChatGPT subscription does not cover it.</li>}
        {maker === "gemini" && <li>Set up billing. Free use has low limits and is not available everywhere.</li>}
        <li>Create a key and paste it below.</li>
      </ol>
      {maker !== "claude" && (
        <p className="hint">New in Kadrigo and not yet tried with a real {name} account. Read the first texts carefully before you describe a whole folder.</p>
      )}
    </>
  );
}
