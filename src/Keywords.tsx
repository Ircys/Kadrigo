import { useEffect, useRef, useState } from "react";
import { Icon } from "./Icons";
import { t } from "./language";
import { parseKeywords } from "./text";
import { follow } from "./zoom";

/** Agencies weigh the first ones most. */
const FIRST = 10;
/** Pixels that the pointer moves before a click becomes a drag. */
const DRAG = 4;

type Props = { value: string; max: number; disabled: boolean; onChange: (value: string) => void };

/** Keywords as tiles that can be dragged into another order. What is being typed already counts, so nothing is lost on the way out. */
export function Keywords({ value, max, disabled, onChange }: Props) {
  const [typed, setTyped] = useState("");
  const [asText, setAsText] = useState(localStorage.getItem("keywords") === "text");
  const [dragged, setDragged] = useState<{ word: string; order: string[] } | null>(null);
  const [active, setActive] = useState(0);
  const list = useRef<HTMLDivElement>(null);
  const focusOn = useRef<number | null>(null);
  useEffect(() => {
    if (focusOn.current === null) return;
    list.current?.querySelectorAll<HTMLElement>(".word")[focusOn.current]?.focus();
    focusOn.current = null;
  });

  const all = parseKeywords(value);
  const draft = typed.trim();
  const words = draft && all[all.length - 1] === draft ? all.slice(0, -1) : all;
  const shown = dragged?.order ?? words;
  const set = (next: string[], rest = draft) => onChange([...next, ...(rest ? [rest] : [])].join(", "));

  function type(text: string) {
    const parts = text.split(/[,;\n]/);
    const rest = parts.pop()!;
    const known = new Set(words.map((word) => word.toLowerCase()));
    const fresh = parts.map((part) => part.trim()).filter((part) => part && !known.has(part.toLowerCase()) && known.add(part.toLowerCase()));
    setTyped(rest);
    set([...words, ...fresh], rest.trim());
  }
  /** What was typed becomes a tile, unless there already is one. */
  function finish() {
    if (words.some((word) => word.toLowerCase() === draft.toLowerCase())) set(words, "");
    setTyped("");
  }
  function move(from: number, to: number) {
    if (to < 0 || to >= words.length) return;
    const next = words.filter((_, i) => i !== from);
    next.splice(to, 0, words[from]);
    focusOn.current = to;
    set(next);
  }
  function remove(index: number) {
    focusOn.current = words.length > 1 ? Math.min(index, words.length - 2) : null;
    set(words.filter((_, i) => i !== index));
  }
  function drag(e: React.PointerEvent, from: number) {
    if (disabled || e.button !== 0 || (e.target as Element).closest("button")) return;
    let order = words;
    let moving = false;
    follow(
      (now) => {
        if (!moving && Math.hypot(now.clientX - e.clientX, now.clientY - e.clientY) < DRAG) return;
        moving = true;
        const over = document.elementFromPoint(now.clientX, now.clientY)?.closest<HTMLElement>(".word");
        if (over && list.current?.contains(over)) {
          const to = Number(over.dataset.index);
          const at = order.indexOf(words[from]);
          if (to !== at) {
            order = order.filter((_, i) => i !== at);
            order.splice(to, 0, words[from]);
          }
        }
        setDragged({ word: words[from], order });
      },
      (done) => {
        setDragged(null);
        if (done && moving) set(order);
      },
    );
  }
  function onKeys(e: React.KeyboardEvent, index: number) {
    const by = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
    if (disabled) return;
    if (by && e.ctrlKey) move(index, index + by);
    else if (by) list.current?.querySelectorAll<HTMLElement>(".word")[index + by]?.focus();
    else if (e.key === "Delete" || e.key === "Backspace") remove(index);
    else return;
    e.preventDefault();
  }
  function change(text: boolean) {
    setAsText(text);
    setTyped("");
    localStorage.setItem("keywords", text ? "text" : "tiles");
  }

  if (asText) {
    return (
      <>
        <textarea aria-label={t("Keywords")} value={value} onChange={(e) => onChange(e.target.value)} />
        <button type="button" className="link" onClick={() => change(false)}>{t("Show as tiles")}</button>
      </>
    );
  }
  return (
    <>
      <div className={`words ${dragged ? "dragging" : ""}`} ref={list} onClick={(e) => e.target === list.current && list.current.querySelector("input")?.focus()}>
        {shown.map((word, i) => (
          <span
            key={`${word} ${shown.indexOf(word) === i ? "" : i}`}
            data-index={i}
            className={`word ${i < FIRST ? "first" : ""} ${i >= max ? "extra" : ""} ${dragged?.word === word ? "moving" : ""}`}
            role="group"
            aria-label={word}
            tabIndex={i === Math.min(active, shown.length - 1) ? 0 : -1}
            onFocus={() => setActive(i)}
            onPointerDown={(e) => drag(e, i)}
            onKeyDown={(e) => e.target === e.currentTarget && onKeys(e, i)}
          >
            {word}
            <button type="button" tabIndex={-1} aria-label={t("Remove {name}", { name: word })} onClick={() => remove(i)}><Icon name="close" /></button>
          </span>
        ))}
        <input
          aria-label={t("Keywords")}
          placeholder={words.length ? "" : t("boat, harbor")}
          value={typed}
          onChange={(e) => type(e.target.value)}
          onBlur={finish}
          onKeyDown={(e) => {
            if (e.key === "Enter") finish();
            // Brings the last tile back for a correction.
            else if (e.key === "Backspace" && !typed && words.length) setTyped(words[words.length - 1]);
            else return;
            e.preventDefault();
          }}
        />
      </div>
      <p className="hint">
        {words.length > 1 && `${t("Drag to change the order. The first 10 matter most.")} `}
        <button type="button" className="link" onClick={() => change(true)}>{t("Edit as text")}</button>
      </p>
    </>
  );
}
