import { useRef, useState } from "react";
import { api } from "./api";
import { Icon, type IconName } from "./Icons";

type State = { icon: IconName; label: string; hint?: string; busy?: boolean; newer?: { version: string; ready: boolean } };

const START: State = { icon: "again", label: "Update" };

/** Looks for a newer version, and with the next click installs it. `onLeave` saves the work before the app closes. */
export function UpdateButton({ busy, onLeave, onDownload }: { busy: boolean; onLeave: () => Promise<unknown>; onDownload: () => void }) {
  const [state, setState] = useState(START);
  const working = useRef(busy);
  working.current = busy;

  async function check() {
    setState({ icon: "again", label: "Checking…", busy: true });
    try {
      const newer = await api.checkUpdate();
      if (newer) setState({ icon: "download", label: newer.ready ? "Install" : "Download", hint: `Version ${newer.version} is out`, newer });
      else setState({ icon: "check", label: "Latest", hint: "You have the latest version" });
    } catch (e) {
      setState({ icon: "alert", label: "Try again", hint: String(e) });
    }
  }

  async function install() {
    const show = (part: number) => setState({ icon: "download", label: `${Math.floor(part * 100)}%`, hint: "Downloading. Kadrigo will close and open again.", busy: true });
    show(0);
    try {
      await api.downloadUpdate(show);
      while (working.current) {
        setState({ icon: "download", label: "Waiting", hint: "Kadrigo will update when the current work is done.", busy: true });
        await new Promise((done) => setTimeout(done, 500));
      }
      await onLeave();
      await api.installUpdate();
    } catch (e) {
      setState({ icon: "alert", label: "Try again", hint: String(e) });
    }
  }

  const { newer } = state;
  return (
    <>
      <button
        className={`update ${newer ? "ready" : ""}`}
        aria-label={newer ? `${state.label} version ${newer.version}` : state === START ? "Check for updates" : state.label}
        title={state.hint ?? "Check for updates"}
        disabled={state.busy}
        onClick={newer ? (newer.ready ? install : onDownload) : check}
      >
        <Icon name={state.icon} /> <span>{state.label}</span>
      </button>
      {state.hint && <p key={state.hint} className="hint" role="status">{state.hint}</p>}
    </>
  );
}
