import { useEffect, useRef, useState } from "react";
import { api, type Cuts } from "./api";
import type { Item } from "./item";
import { clock } from "./text";

/** Agencies take clips of 5 to 60 seconds. */
const LENGTH = { min: 5, max: 60 };

type Props = { item: Item; part?: [number, number]; onClose: () => void; onTrim: (start: number, end: number) => void };

/** Picks the first and the last frame of a new, shorter clip. */
export function TrimDialog({ item, part, onClose, onTrim }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [cuts, setCuts] = useState<Cuts | null>(null);
  const [first, setFirst] = useState(0);
  const [last, setLast] = useState(0);
  const [error, setError] = useState("");
  const total = item.info!.duration;

  useEffect(() => {
    dialog.current?.showModal();
    api.cuts(item.id).then(
      (found) => {
        setCuts(found);
        // Stay inside the suggested part, with some room for rounding.
        const from = part ? found.starts.findIndex((time) => time >= part[0] - 0.05) : 0;
        const to = part ? found.ends.filter((time) => time <= part[1] + 0.05).length - 1 : -1;
        setFirst(Math.max(0, from));
        setLast(to < 0 ? found.ends.length - 1 : to);
      },
      (e) => setError(String(e)),
    );
  }, [item.id, part]);

  const start = cuts?.starts[first] ?? 0;
  const end = cuts?.ends[last] ?? total;
  const length = end - start;
  const whole = first === 0 && last === (cuts?.ends.length ?? 0) - 1;
  const percent = (seconds: number) => `${(seconds / total) * 100}%`;

  return (
    <dialog ref={dialog} className="trim" onClose={onClose}>
      <h2>Trim {item.name}</h2>
      {error && <p className="error" role="alert">{error}</p>}
      <div className="ends">
        <End id={item.id} label="First frame" at={start} time={start} index={first} count={cuts?.starts.length ?? 0} onChange={setFirst} />
        <End id={item.id} label="Last frame" at={Math.max(0, end - 1.5 / (item.info!.fps || 25))} time={end} index={last} count={cuts?.ends.length ?? 0} onChange={setLast} />
      </div>
      <div className="part" aria-hidden="true">
        <i style={{ left: percent(start), width: percent(Math.max(0, length)) }} />
      </div>
      <p>
        {length > 0 ? `${length.toFixed(1)} s of ${total.toFixed(1)} s` : "The end has to come after the start."}
        {length > 0 && length < LENGTH.min && <span className="over"> Agencies want at least {LENGTH.min} s.</span>}
        {length > LENGTH.max && <span className="over"> Agencies take up to {LENGTH.max} s.</span>}
      </p>
      <p className="hint">
        The quality stays the same, so the start can only move to certain frames. The new clip goes to the Trimmed folder in your originals.
      </p>
      <div className="actions">
        <button className="quiet" onClick={onClose}>Cancel</button>
        <button
          className="primary"
          disabled={!cuts || length <= 0 || whole}
          onClick={() => {
            onClose();
            onTrim(start, end);
          }}
        >
          Save as new clip
        </button>
      </div>
    </dialog>
  );
}

type EndProps = { id: number; label: string; at: number; time: number; index: number; count: number; onChange: (index: number) => void };

function End({ id, label, at, time, index, count, onChange }: EndProps) {
  const [picture, setPicture] = useState("");
  useEffect(() => {
    let current = true;
    // Wait until the slider rests: a frame of a 4K clip takes a moment to load.
    const timer = setTimeout(() => api.still(id, at).then((url) => current && setPicture(url), () => {}), 150);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [id, at]);
  return (
    <div className="end">
      <div className="still">{picture && <img src={picture} alt="" />}</div>
      <label>
        <span>
          {label} <b>{clock(time)}</b>
        </span>
        <input type="range" min={0} max={Math.max(0, count - 1)} value={index} disabled={count < 2} onChange={(e) => onChange(Number(e.target.value))} />
      </label>
      <div className="buttons">
        <button aria-label={`${label}: earlier`} disabled={index <= 0} onClick={() => onChange(index - 1)}>Earlier</button>
        <button aria-label={`${label}: later`} disabled={index >= count - 1} onClick={() => onChange(index + 1)}>Later</button>
      </div>
    </div>
  );
}
