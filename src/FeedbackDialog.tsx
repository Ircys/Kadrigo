import { useEffect, useState } from "react";
import { api } from "./api";
import { said, t } from "./language";
import { useModal } from "./modal";

/** `details` say what the app was doing, without names of files and folders. Nothing is sent from here. */
export function FeedbackDialog({ details, onClose }: { details: string; onClose: () => void }) {
  const dialog = useModal();
  const [system, setSystem] = useState("Windows");
  const [copied, setCopied] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => void windows().then(setSystem, () => {}), []);
  const text = `${details}\nSystem: ${system}`;
  const act = (work: Promise<void>, then?: () => void) => work.then(then, (e) => setError(String(e)));

  return (
    <dialog ref={dialog} className="feedback" onClose={onClose}>
      <h2>{t("Send feedback")}</h2>
      <p>{t("Tell us whether the agencies accepted your files, what did not work and what you miss in the app.")}</p>
      <label>
        {t("Details for a bug report")}
        <textarea readOnly rows={Math.min(12, text.split("\n").length + 1)} value={text} />
      </label>
      <p className="hint">{t("The details do not include names of your files or folders. Kadrigo does not send them by itself: copy them and paste them into the form.")}</p>
      {error && <p className="error" role="alert">{said(error)}</p>}
      <div className="actions">
        <button className="quiet" onClick={onClose}>{t("Close")}</button>
        <button onClick={() => act(api.copy(text), () => setCopied(true))}>{copied ? t("Copied") : t("Copy details")}</button>
        <button data-first className="primary" onClick={() => act(api.openPage("feedback"))}>{t("Open the form")}</button>
      </div>
    </dialog>
  );
}

type Hints = { getHighEntropyValues(names: string[]): Promise<{ platformVersion?: string }> };
/** Windows 11 calls itself Windows 10 everywhere else. */
async function windows() {
  const hints = (navigator as { userAgentData?: Hints }).userAgentData;
  const { platformVersion = "" } = (await hints?.getHighEntropyValues(["platformVersion"])) ?? {};
  return `Windows ${parseInt(platformVersion) >= 13 ? 11 : 10} (${platformVersion || "unknown"})`;
}
