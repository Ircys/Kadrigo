import { t } from "./language";
import { useModal } from "./modal";

type Props = { name: string; company: string; clip: boolean; pictures: number; price: string; onClose: () => void; onTrim: () => void; onCheck: () => void };

/** Says what the check costs, and who gets paid, before it starts. */
export function CheckDialog({ name, company, clip, pictures, price, onClose, onTrim, onCheck }: Props) {
  const dialog = useModal();
  const leave = (then: () => void) => () => {
    onClose();
    then();
  };
  return (
    <dialog ref={dialog} onClose={onClose}>
      <h2>{t("Check {name} for brands?", { name })}</h2>
      <p>
        {t(clip ? "The AI will examine {n} large frames of this clip." : "The AI will examine {n} large parts of this photo.", { n: pictures })}{" "}
        {t("Cost: {price}, charged to your {company} account.", { price, company })}
      </p>
      {clip && (
        <p>{t("A shorter clip costs less to check. If you know which part has no logos, trim the clip first.")}</p>
      )}
      <p className="hint">{t("The check covers brands and readable text, but not faces.")}</p>
      <div className="actions">
        <button className="quiet" onClick={onClose}>{t("Cancel")}</button>
        {clip && <button onClick={leave(onTrim)}>{t("Trim first")}</button>}
        <button data-first className="primary" onClick={leave(onCheck)}>{t("Check")}</button>
      </div>
    </dialog>
  );
}
