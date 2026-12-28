import { advice, faultName, faultsOf } from "./faults";
import type { Item } from "./item";
import { t } from "./language";
import { useModal } from "./modal";

type Props = {
  /** The checked files, also the ones without problems. */
  items: Item[];
  onAccept: (id: number) => void;
  onLeaveOut: (id: number, out: boolean) => void;
  onShow: (id: number) => void;
  onClose: () => void;
};

/** What the check found. The user decides which files to leave out. */
export function QualityDialog({ items, onAccept, onLeaveOut, onShow, onClose }: Props) {
  const dialog = useModal();
  const listed = items.filter((item) => faultsOf(item).length || item.info?.blurred);
  const left = listed.filter((item) => !item.out).length;
  const good = items.length - listed.length;

  return (
    <dialog ref={dialog} className="quality" aria-label={t("Check before upload")} onClose={onClose}>
      <h2>{left ? t("{n} {n:file needs|files need} a look", { n: left }) : t("No problems found")}</h2>
      <p className="hint">
        {listed.length > 0 && good > 0 && t("No problems in the other {n} {n:file|files}.", { n: good })}{" "}
        {t("The check covers shake, flicker, noise, light, focus and the horizon. The agency still has the last word.")}
      </p>
      {listed.length > 0 && (
        <ul>
          {listed.map((item) => {
            const show = t("Show {name}", { name: item.name });
            return (
              <li key={item.id} className={item.out ? "out" : ""}>
                <button className="thumb" aria-label={show} title={show} onClick={() => (onClose(), onShow(item.id))}><img src={item.thumb} alt="" /></button>
                <div>
                  <b title={item.name}>{item.name}</b>
                  {faultsOf(item).map((problem) => <p key={problem.fault}>{faultName(problem)} <span className="hint">{advice(problem)}</span></p>)}
                  {item.info?.blurred && <p>{t("Out of focus")}</p>}
                </div>
                <div className="does">
                  {item.out ? (
                    <button onClick={() => onLeaveOut(item.id, false)}>{t("Put back")}</button>
                  ) : (
                    <>
                      <button title={t("The file stays in its folder")} onClick={() => onLeaveOut(item.id, true)}>{t("Leave out")}</button>
                      {faultsOf(item).length > 0 && <button className="quiet" title={t("The app will not mention it again")} onClick={() => onAccept(item.id)}>{t("It is fine")}</button>}
                    </>
                  )}
                </div>
              </li>
            );
          })}
        </ul>
      )}
      <div className="actions">
        <button data-first className="primary" onClick={onClose}>{t("Close")}</button>
      </div>
    </dialog>
  );
}
