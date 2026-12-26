import type { Saving } from "./api";
import { language, LANGUAGES, t, type Language } from "./language";
import { NAMES, type Chosen } from "./makers";
import { limit, spent } from "./spending";
import { dollars } from "./text";
import { useModal } from "./modal";

type Props = {
  version: string;
  chosen: Chosen;
  ready: boolean;
  agencies: string;
  busy: boolean;
  saving: Saving;
  onShort: (on: boolean) => void;
  onConvert: (on: boolean) => void;
  onSilent: (on: boolean) => void;
  onLanguage: (language: Language) => void;
  onKey: () => void;
  onAgencies: () => void;
  onNews: () => void;
  onClose: () => void;
};

/** Settings of the whole app. Those of one folder are in the panel next to its files. */
export function SettingsDialog(props: Props) {
  const dialog = useModal();
  const { chosen, ready, agencies, busy, saving } = props;
  const instead = (open: () => void) => () => {
    props.onClose();
    open();
  };
  const most = limit();

  return (
    <dialog ref={dialog} className="settings" onClose={props.onClose}>
      <h2>{t("Settings")}</h2>
      <div>
        <label className="setting">
          <span>
            {t("Language")}
            <span className="hint">{t("AI descriptions stay in English")}</span>
          </span>
          <select value={language} disabled={busy} onChange={(e) => props.onLanguage(e.target.value as Language)}>
            {LANGUAGES.map(([id, name]) => <option key={id} value={id}>{name}</option>)}
          </select>
        </label>
        <div className="setting">
          <span>
            AI
            <span className="hint">
              {!ready
                ? t("Not set up yet")
                : chosen.maker === "local"
                  ? t("{model} on this computer, free", { model: chosen.model })
                  : [NAMES[chosen.maker].name, t("{price} spent this month", { price: dollars(spent()) }), most === null ? t("no limit") : t("limit {price}", { price: dollars(most) })].join(", ")}
            </span>
          </span>
          <button onClick={instead(props.onKey)}>{ready ? t("Change") : t("Set up")}</button>
        </div>
        <div className="setting">
          <span>
            {t("Agencies")}
            <span className="hint">{agencies || t("None selected")}</span>
          </span>
          <button disabled={busy} onClick={instead(props.onAgencies)}>{t("Change")}</button>
        </div>
      </div>
      <h3>{t("Copies")}</h3>
      <div>
        <Switch name={t("Simple names")} hint={t("Up to 30 characters, no accents")} on={saving.short} disabled={busy} onChange={props.onShort} />
        <Switch name={t("Convert to JPG in sRGB and H.264")} hint={t("Only files in formats that agencies refuse")} on={saving.convert} disabled={busy} onChange={props.onConvert} />
        <Switch name={t("Clips without sound")} hint={t("Shutterstock accepts sound only when it matters")} on={saving.silent} disabled={busy} onChange={props.onSilent} />
      </div>
      <h3>{t("Version")}</h3>
      <div>
        <div className="setting">
          <span>
            Kadrigo {props.version} alpha
            <span className="hint">{t("To update, click the button in the top left corner")}</span>
          </span>
          <button onClick={instead(props.onNews)}>{t("What's new")}</button>
        </div>
      </div>
      <p className="hint">{t("Kadrigo keeps your descriptions on this computer, even before you save the copies.")}</p>
      <div className="actions">
        <button data-first className="primary" onClick={props.onClose}>{t("Done")}</button>
      </div>
    </dialog>
  );
}

function Switch(props: { name: string; hint: string; on: boolean; disabled: boolean; onChange: (on: boolean) => void }) {
  return (
    <label className="setting switch">
      <span>
        {props.name}
        <span className="hint">{props.hint}</span>
      </span>
      <input type="checkbox" checked={props.on} disabled={props.disabled} onChange={(e) => props.onChange(e.target.checked)} />
    </label>
  );
}
