import { useState } from "react";
import type { Fault, Problem } from "./api";
import { cure, faultName, faultsOf } from "./faults";
import { Icon } from "./Icons";
import type { Item } from "./item";
import { t } from "./language";
import { useModal } from "./modal";

export type Repair = { item: Item; problems: Problem[] };
type Props = {
  /** The checked files, also the ones without problems. */
  items: Item[];
  /** Repaired files by the ids of their originals. */
  repaired: Map<number, Item>;
  onRepair: (list: Repair[]) => void;
  onAccept: (id: number) => void;
  onLeaveOut: (id: number, out: boolean) => void;
  onCompare: (ids: number[]) => void;
  onUndo: (original: number, made: number) => void;
  onShow: (id: number) => void;
  onClose: () => void;
};

/** What the check found, with a repair for each problem that has one. */
export function QualityDialog({ items, repaired, onRepair, onAccept, onLeaveOut, onCompare, onUndo, onShow, onClose }: Props) {
  const dialog = useModal();
  /** Repairs that the user does not want, by file. */
  const [skipped, setSkipped] = useState<Record<number, Fault[]>>({});
  const listed = items.filter((item) => faultsOf(item).length || item.info?.blurred);
  const wanted = (item: Item) => faultsOf(item).filter((problem) => cure(problem) && !skipped[item.id]?.includes(problem.fault));
  const waiting = listed.filter((item) => !item.out && !repaired.has(item.id) && wanted(item).length);
  const left = listed.filter((item) => !item.out && !repaired.has(item.id)).length;
  const fixed = listed.filter((item) => repaired.has(item.id)).length;
  const title = left ? t("{n} {n:file needs|files need} a look", { n: left }) : fixed ? t("Repaired {n} {n:file|files}", { n: fixed }) : t("No problems found");
  const good = items.length - listed.length;
  const leave = (then: () => void) => () => {
    onClose();
    then();
  };
  const toggle = (id: number, fault: Fault) =>
    setSkipped((all) => ({ ...all, [id]: all[id]?.includes(fault) ? all[id].filter((one) => one !== fault) : [...(all[id] ?? []), fault] }));

  return (
    <dialog ref={dialog} className="quality" aria-label={t("Check before upload")} onClose={onClose}>
      <h2>{title}</h2>
      <p className="hint">
        {listed.length > 0 && good > 0 && t("No problems in the other {n} {n:file|files}.", { n: good })}{" "}
        {t("The check covers shake, flicker, noise, light, focus and the horizon. The agency still has the last word.")}
      </p>
      {listed.length > 0 && (
        <ul>
          {listed.map((item) => {
            const made = repaired.get(item.id);
            return (
              <li key={item.id} className={item.out && !made ? "out" : ""}>
                <button className="thumb" aria-label={t("Show {name}", { name: item.name })} title={t("Show {name}", { name: item.name })} onClick={leave(() => onShow(made?.id ?? item.id))}><img src={(made ?? item).thumb} alt="" /></button>
                <div>
                  <b title={item.name}>{item.name}</b>
                  {made ? (
                    <p className="good"><Icon name="check" /> {t("Repaired as {name}", { name: made.name })}</p>
                  ) : (
                    <>
                      {faultsOf(item).map((problem) => (
                        <label key={problem.fault}>
                          {cure(problem) ? <input type="checkbox" disabled={item.out} checked={!skipped[item.id]?.includes(problem.fault)} onChange={() => toggle(item.id, problem.fault)} /> : <span className="none" />}
                          <span>{faultName(problem)} <span className="hint">{cure(problem) || t("Cannot be repaired")}</span></span>
                        </label>
                      ))}
                      {item.info?.blurred && <label><span className="none" /><span>{t("Out of focus")} <span className="hint">{t("Cannot be repaired")}</span></span></label>}
                    </>
                  )}
                  {made && faultsOf(made).length > 0 && <p className="limit">{t("Still there: {list}", { list: faultsOf(made).map(faultName).join(", ") })}</p>}
                </div>
                <div className="does">
                  {made ? (
                    <>
                      <button onClick={leave(() => onCompare([item.id, made.id]))}>{t("Compare")}</button>
                      <button className="quiet" onClick={() => onUndo(item.id, made.id)}>{t("Undo")}</button>
                    </>
                  ) : item.out ? (
                    <button className="quiet" onClick={() => onLeaveOut(item.id, false)}>{t("Put back")}</button>
                  ) : (
                    <>
                      {wanted(item).length > 0 && <button onClick={leave(() => onRepair([{ item, problems: wanted(item) }]))}>{t("Repair")}</button>}
                      <div>
                        {faultsOf(item).length > 0 && <button className="quiet" title={t("The app will not mention it again")} onClick={() => onAccept(item.id)}>{t("It is fine")}</button>}
                        <button className="quiet" title={t("The file stays in its folder")} onClick={() => onLeaveOut(item.id, true)}>{t("Leave out")}</button>
                      </div>
                    </>
                  )}
                </div>
              </li>
            );
          })}
        </ul>
      )}
      {waiting.length > 0 && <p className="hint">{t("A repair makes a new file, which takes the place of the original on the list. The original stays in its folder. Clips in 4K can take a few minutes each.")}</p>}
      <div className="actions">
        <button data-first className={waiting.length > 1 ? "quiet" : "primary"} onClick={onClose}>{t("Close")}</button>
        {waiting.length > 1 && <button className="primary" onClick={leave(() => onRepair(waiting.map((item) => ({ item, problems: wanted(item) }))))}>{t("Repair {n} {n:file|files}", { n: waiting.length })}</button>}
      </div>
    </dialog>
  );
}
