import { useEffect, useRef, useState } from "react";
import { api, type AiError } from "./api";
import { rich, said, t } from "./language";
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
      <fieldset className="segments" disabled={busy} aria-label={t("Whose AI")}>
        {MAKERS.map((id) => (
          <label key={id}>
            <input type="radio" name="maker" checked={maker === id} onChange={() => setMaker(id)} /> {id === "local" ? t("Local") : NAMES[id].name}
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
            <label htmlFor="model">{t("Model")}</label>
            <div className="model">
              <select id="model" value={model} disabled={!models?.length} onChange={(e) => setModel(e.target.value)}>
                {models?.length ? models.map((id) => <option key={id}>{id}</option>) : <option value={model}>{models ? t("None found") : t("Searching…")}</option>}
              </select>
              <button type="button" disabled={!models} onClick={findModels}>{t("Search again")}</button>
            </div>
          </>
        ) : (
          <>
            <label htmlFor="key">{t("{name} API key", { name })}</label>
            <input
              id="key"
              type="password"
              data-first
              autoComplete="off"
              placeholder={hasKey ? t("Saved. Paste another key to replace it") : t("Paste the key")}
              value={key}
              onChange={(e) => setKey(e.target.value)}
            />
          </>
        )}
        {error && <p className="error" role="alert">{said(error)}</p>}
        {!local && <p className="hint">{t("The key is stored in Windows Credential Manager. Do not share it with anyone.")}</p>}
        {!local && hasKey && (
          <div className="spending">
            <span>{t("Spent this month: {price}", { price: dollars(spent()) })}</span>
            <label>
              {t("Monthly limit, $")}
              <input inputMode="decimal" placeholder={t("none")} value={most} onChange={(e) => setMost(e.target.value)} />
            </label>
            <p className="hint">{t("The limit covers all paid AI used by Kadrigo on this computer. The app stops before exceeding it.")}</p>
          </div>
        )}
        <div className="actions">
          {!local && hasKey && <button type="button" className="quiet" onClick={remove}>{t("Remove key")}</button>}
          <button type="button" onClick={onClose}>{t("Close")}</button>
          <button className="primary" disabled={busy || !complete}>
            {busy ? t("Checking…") : maker === chosen.maker ? t("Save") : local ? t("Use this model") : t("Use {name}", { name })}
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
        <p>{t("The AI runs on this computer. It is free and your files stay here, but the descriptions are simpler and need more corrections.")}</p>
        <ol>
          <li>{rich("Install {ollama} and start it.", { ollama: page("Ollama") })}</li>
          <li>
            {rich("Download a model that can see images: type {command} in the Terminal (3.3 GB).", { command: <code>ollama pull gemma3:4b</code> })}
          </li>
          <li>{t("Choose the model below.")}</li>
        </ol>
        <p className="hint">{t("Without a powerful graphics card, one file can take several minutes. Check for brands works only with a paid AI.")}</p>
      </>
    );
  return (
    <>
      <p>{t("The AI uses your own {company} account. You pay {company} directly for what you use.", { company })}</p>
      <ol>
        <li>{rich("Open the {page} and sign in.", { page: page(t("API keys page")) })}</li>
        {maker === "claude" && <li>{t("Buy credit under Billing. The minimum is $5.")}</li>}
        {maker === "openai" && <li>{t("Add credit under Billing. A ChatGPT subscription does not include the API.")}</li>}
        {maker === "gemini" && <li>{t("Set up billing. The free tier has low limits and is not available in every country.")}</li>}
        <li>{t("Create a key and paste it below.")}</li>
      </ol>
      {maker !== "claude" && (
        <p className="hint">{t("Not yet tested with a real {name} account. Try it on a few files before you describe a whole folder.", { name })}</p>
      )}
    </>
  );
}
