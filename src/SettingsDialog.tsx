import type { Saving } from "./api";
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
            Kadrigo {props.version} alpha
            <span className="hint">Update it with the button next to the name, in the top left corner</span>
          </span>
          <button onClick={instead(props.onNews)}>What's new</button>
        </div>
      </div>
      <p className="hint">Texts are kept on this computer while you work, also before you save the copies.</p>
      <div className="actions">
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
