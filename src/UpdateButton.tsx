import { useRef, useState } from "react";
import { api } from "./api";
import { Icon, type IconName } from "./Icons";
import { said, t } from "./language";

type State = { icon: IconName; label: string; hint?: string; busy?: boolean; newer?: { version: string; ready: boolean } };

const START: State = { icon: "again", label: t("Update") };

/** Looks for a newer version, and with the next click installs it. `onLeave` saves the work before the app closes. */
export function UpdateButton({ busy, onLeave, onDownload }: { busy: boolean; onLeave: () => Promise<unknown>; onDownload: () => void }) {
  const [state, setState] = useState(START);
  const working = useRef(busy);
  working.current = busy;

  async function check() {
    setState({ icon: "again", label: t("Checking…"), busy: true });
    try {
      const newer = await api.checkUpdate();
      if (newer) setState({ icon: "download", label: newer.ready ? t("Install") : t("Download"), hint: t("Version {version} is available", { version: newer.version }), newer });
      else setState({ icon: "check", label: t("Up to date"), hint: t("You have the latest version") });
    } catch (e) {
      setState({ icon: "alert", label: t("Try again"), hint: said(String(e)) });
    }
  }

  async function install() {
    const show = (part: number) => setState({ icon: "download", label: `${Math.floor(part * 100)}%`, hint: t("Downloading. Kadrigo will restart when it is ready."), busy: true });
    show(0);
    try {
      await api.downloadUpdate(show);
      // An open window can hold a retouched photo that is not saved yet.
      while (working.current || document.querySelector("dialog[open]")) {
        setState({ icon: "download", label: t("Waiting"), hint: t("Kadrigo will update as soon as the current task is finished."), busy: true });
        await new Promise((done) => setTimeout(done, 500));
      }
      await onLeave();
      await api.installUpdate();
    } catch (e) {
      setState({ icon: "alert", label: t("Try again"), hint: said(String(e)) });
    }
  }

  const { newer } = state;
  return (
    <>
      <button
        className={`update ${newer ? "ready" : ""}`}
        aria-label={newer ? t("{action} version {version}", { action: state.label, version: newer.version }) : state === START ? t("Check for updates") : state.label}
        title={state.hint ?? t("Check for updates")}
        disabled={state.busy}
        onClick={newer ? (newer.ready ? install : onDownload) : check}
      >
        <Icon name={state.icon} /> <span>{state.label}</span>
      </button>
      {state.hint && <p key={state.hint} className="hint" role="status">{state.hint}</p>}
    </>
  );
}
