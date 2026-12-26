import { useEffect, useRef, useState } from "react";
import { api, pool } from "./api";
import type { Item } from "./item";
import { said, t } from "./language";
import { useModal } from "./modal";
import { details } from "./text";
import { follow } from "./zoom";

/** More pictures would be too small to compare. */
export const MOST = 6;
const CLOSEST = 10;
/** The moved part, in widths and heights of one picture, so it is the same place in all of them. */
type Look = { zoom: number; x: number; y: number };

const inside = ({ zoom, x, y }: Look): Look => {
  const edge = (zoom - 1) / 2;
  const within = (value: number) => Math.min(edge, Math.max(-edge, value));
  return { zoom, x: within(x), y: within(y) };
};

type Props = { items: Item[]; busy: boolean; onLeaveOut: (ids: number[], out: boolean) => void; onClose: () => void };

/** Similar shots next to each other. Zooming and moving one of them does the same with the others. */
export function CompareDialog({ items, busy, onLeaveOut, onClose }: Props) {
  const dialog = useModal();
  const panes = useRef<HTMLDivElement>(null);
  const [look, setLook] = useState<Look>({ zoom: 1, x: 0, y: 0 });

  const [large, setLarge] = useState<Record<number, { url?: string; error?: string }>>({});
  useEffect(() => {
    let here = true;
    // Large photos need a lot of memory, so not all of them at once.
    void pool(items.map(({ id }) => id), 2, async (id) => {
      const made = await api.closeup(id).then((url) => ({ url }), (e) => ({ error: String(e) }));
      if (here) setLarge((all) => ({ ...all, [id]: made }));
    }, () => !here);
    return () => void (here = false);
  }, []);

  useEffect(() => {
    const box = panes.current!;
    const wheel = (e: WheelEvent) => {
      const picture = (e.target as Element).closest(".pane .view")?.getBoundingClientRect();
      if (!picture) return;
      e.preventDefault();
      // The point under the pointer stays where it is.
      const [px, py] = [(e.clientX - picture.left) / picture.width - 0.5, (e.clientY - picture.top) / picture.height - 0.5];
      setLook((now) => {
        const zoom = Math.min(CLOSEST, Math.max(1, now.zoom * (e.deltaY < 0 ? 1.25 : 0.8)));
        const grown = zoom / now.zoom;
        return inside({ zoom, x: px - (px - now.x) * grown, y: py - (py - now.y) * grown });
      });
    };
    box.addEventListener("wheel", wheel, { passive: false });
    return () => box.removeEventListener("wheel", wheel);
  }, []);
  function drag(e: React.PointerEvent) {
    const { width, height } = e.currentTarget.getBoundingClientRect();
    const from = look;
    follow((now) => setLook(inside({ ...from, x: from.x + (now.clientX - e.clientX) / width, y: from.y + (now.clientY - e.clientY) / height })), () => {});
  }

  // Wide pictures come out larger in two rows.
  const wide = items.filter(({ info }) => info && info.width > info.height).length > items.length / 2;
  const columns = Math.min(items.length, wide && items.length < 5 ? 2 : 3);

  return (
    <dialog ref={dialog} className="compare" aria-label={t("Compare similar files")} onClose={onClose}>
      <header>
        <h2>{t("Compare similar files")}</h2>
        <span className="hint">{t("Zoom with the wheel and drag to move. All the pictures move together.")}</span>
        <button data-first onClick={onClose}>{t("Done")}</button>
      </header>
      <div className="panes" style={{ gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))` }} ref={panes}>
        {items.map((item) => (
          <section key={item.id} className={`pane ${item.out ? "out" : ""}`} aria-label={item.name}>
            <Picture url={large[item.id]?.url ?? item.thumb} error={large[item.id]?.error} look={look} onPointerDown={drag} />
            <footer>
              <div>
                <b title={item.name}>{item.name}</b>
                <span className="hint">{item.out ? t("Left out") : item.info && details(item.info, item.kind)}</span>
              </div>
              <button className="quiet" disabled={busy} onClick={() => onLeaveOut([item.id], !item.out)}>{item.out ? t("Put back") : t("Leave out")}</button>
              <button
                disabled={busy}
                onClick={() => {
                  onLeaveOut([item.id], false);
                  onLeaveOut(items.filter((other) => other !== item).map((other) => other.id), true);
                }}
              >
                {t("Keep only this one")}
              </button>
            </footer>
          </section>
        ))}
      </div>
    </dialog>
  );
}

/** The thumbnail at once, and then a picture large enough to judge the focus. */
function Picture({ url, error, look, onPointerDown }: { url?: string; error?: string; look: Look; onPointerDown: (e: React.PointerEvent) => void }) {
  return (
    <div className="view" onPointerDown={onPointerDown}>
      <img src={url} alt="" draggable={false} style={{ transform: `translate(${look.x * 100}%, ${look.y * 100}%) scale(${look.zoom})` }} />
      {error && <p className="error" role="alert">{said(error)}</p>}
    </div>
  );
}
