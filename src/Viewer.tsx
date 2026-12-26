import { useEffect, useRef, useState } from "react";
import { api } from "./api";
import type { Item } from "./item";
import { number, said, t } from "./language";

type Frames = Awaited<ReturnType<typeof api.frames>>;

/** A larger look at one file. A clip shows the frames that the AI gets. */
export function Viewer({ item, onClose }: { item: Item; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [frames, setFrames] = useState<Frames>([]);
  const [index, setIndex] = useState(0);
  const [error, setError] = useState("");
  useEffect(() => {
    dialog.current?.showModal();
    api.frames(item.id).then(setFrames, (e) => setError(String(e)));
  }, [item.id]);

  const go = (step: number) => setIndex((i) => Math.min(Math.max(i + step, 0), Math.max(frames.length - 1, 0)));
  const keys = (e: React.KeyboardEvent) => {
    if (e.key === "ArrowRight") go(1);
    if (e.key === "ArrowLeft") go(-1);
  };

  return (
    <dialog ref={dialog} className="viewer" aria-label={item.name} onClose={onClose} onKeyDown={keys} onClick={(e) => e.target === dialog.current && onClose()}>
      <header>
        <h3>{item.name}</h3>
        <button onClick={onClose}>{t("Close")}</button>
      </header>
      {error ? <p className="error" role="alert">{said(error)}</p> : <img src={frames[index]?.url ?? item.thumb} alt="" />}
      {frames.length > 1 && (
        <div className="strip">
          {frames.map((frame, i) => (
            <button key={frame.at} aria-label={t("Frame at {time} s", { time: number(frame.at, 1, 1) })} aria-pressed={i === index} onClick={() => setIndex(i)}>
              <img src={frame.url} alt="" />
              <span>{number(frame.at, 1, 1)} s</span>
            </button>
          ))}
        </div>
      )}
    </dialog>
  );
}
