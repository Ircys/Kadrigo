import { useState } from "react";
import { api, type Saving } from "./api";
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
  onKey: () => void;
  onAgencies: () => void;
  onNews: () => void;
  onDownload: () => void;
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
  const [update, setUpdate] = useState<{ text: string; newer?: boolean; checking?: boolean }>({ text: "Connects to GitHub only when you click" });
  async function check() {
    setUpdate({ text: "Checking…", checking: true });
    try {
      const newer = await api.checkUpdate();
      setUpdate(newer ? { text: `Version ${newer} is out`, newer: true } : { text: "You have the latest version" });
    } catch (e) {
      setUpdate({ text: String(e) });
    }
  }

  return (
    <dialog ref={dialog} className="settings" onClose={props.onClose}>
      <h2>Settings</h2>
      <div>
        <label className="setting">
          <span>
            Language
            <span className="hint">More European languages are planned</span>
          </span>
          <select defaultValue="en">
            <option value="en">English</option>
          </select>
        </label>
        <div className="setting">
          <span>
            AI
            <span className="hint">
              {!ready
                ? "Not set up yet"
                : chosen.maker === "local"
                  ? `${chosen.model} on this computer, free`
                  : `${NAMES[chosen.maker].name}, ${dollars(spent())} spent this month, ${most === null ? "no limit" : `limit $${most}`}`}
            </span>
          </span>
          <button onClick={instead(props.onKey)}>{ready ? "Change" : "Set up"}</button>
        </div>
        <div className="setting">
          <span>
            Agencies
            <span className="hint">{agencies || "None chosen"}</span>
          </span>
          <button disabled={busy} onClick={instead(props.onAgencies)}>Change</button>
        </div>
      </div>
      <h3>Copies</h3>
      <div>
        <Switch name="Simple names" hint="Up to 30 characters, no accents" on={saving.short} disabled={busy} onChange={props.onShort} />
        <Switch name="Convert to JPG in sRGB and H.264" hint="Only files that agencies do not take as they are" on={saving.convert} disabled={busy} onChange={props.onConvert} />
        <Switch name="Clips without sound" hint="Shutterstock takes sound only if it adds something" on={saving.silent} disabled={busy} onChange={props.onSilent} />
      </div>
      <h3>Version</h3>
      <div>
        <div className="setting">
          <span>
            Kadrigo {props.version} beta
            <span className="hint" aria-live="polite">{update.text}</span>
          </span>
          {update.newer ? <button className="primary" onClick={props.onDownload}>Download</button> : <button disabled={update.checking} onClick={check}>Check for updates</button>}
        </div>
      </div>
      <p className="hint">Texts are kept on this computer while you work, also before you save the copies.</p>
      <div className="actions">
        <button className="quiet" onClick={instead(props.onNews)}>What's new</button>
        <button data-first className="primary" onClick={props.onClose}>Done</button>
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
