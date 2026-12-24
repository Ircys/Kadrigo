import { useEffect, useRef, useState } from "react";
import { api, type Effect, type Followed, type Rect } from "./api";
import { Icon } from "./Icons";
import type { Item } from "./item";
import { dragTime, Filmstrip, nearest, PlayButtons, usePlayable, usePlayer } from "./player";
import { Choice, Leave, whole } from "./RetouchEditor";
import { clock } from "./text";
import { follow, pointIn, useZoom } from "./zoom";

type Mark = Followed & { effect: Effect; place: Rect };
type Clip = { width: number; height: number; frames: number[] };
type Props = { item: Item; editorial: boolean; onClose: () => void; onSave: () => void };

const EFFECTS = [["remove", "Remove"], ["blur", "Blur"]] as const;

/** Full window for one clip: a rectangle drawn on one frame follows the thing under it through the others. */
export function ClipEditor({ item, editorial, onClose, onSave }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const track = useRef<HTMLDivElement>(null);
  const original = useRef<HTMLVideoElement>(null);
  const saving = useRef(false);
  const stopped = useRef(false);
  const [clip, setClip] = useState<Clip | null>(null);
  const [effect, setEffect] = useState<Effect>("remove");
  const [marks, setMarks] = useState<Mark[]>([]);
  const [drawn, setDrawn] = useState<Rect | null>(null);
  const [draft, setDraft] = useState("");
  const [busy, setBusy] = useState("");
  const [comparing, setComparing] = useState(false);
  const [leaving, setLeaving] = useState(false);
  const [error, setError] = useState("");
  const url = usePlayable(item.id, setError);
  const { frame, paper, scale, width, height, buttons } = useZoom(clip);

  useEffect(() => {
    dialog.current?.showModal();
    dialog.current?.focus();
    let current = true;
    api.clip.open(item.id).then((opened) => current && setClip(opened), (e) => current && setError(String(e)));
    return () => {
      current = false;
      if (!saving.current) void api.clip.close(item.id);
    };
  }, [item.id]);
  useEffect(() => () => URL.revokeObjectURL(draft), [draft]);

  const [frames] = useState(() => [0, item.info!.duration]);
  const times = clip?.frames ?? frames;
  const count = times.length - 1;
  const total = times[count];
  const { now, playing, show, toggle, events } = usePlayer(times, 0, count, setError);
  const ready = !!clip && !!url;
  const free = ready && !busy;

  // The clip without changes lies below, at the same frame.
  useEffect(() => {
    if (original.current && !playing) original.current.currentTime = (times[now] + times[now + 1]) / 2;
  }, [now, playing, times, url]);

  /** Changes the marks and shows the clip with them. */
  async function change(label: string, make: () => Promise<Mark[]>) {
    stopped.current = false;
    setError("");
    setBusy(label);
    try {
      const next = await make();
      setMarks(next);
      setBusy("Preparing the preview…");
      setDraft(next.length > 0 ? URL.createObjectURL(new Blob([await api.clip.draft(item.id)], { type: "video/mp4" })) : "");
    } catch (e) {
      if (!stopped.current) setError(String(e));
    }
    setBusy("");
    setDrawn(null);
  }
  const add = (place: Rect) =>
    change("Following it through the clip…", async () => {
      const found = await api.clip.mark(item.id, effect, now, place, (part) => {
        if (!stopped.current) setBusy(`Following it through the clip… ${Math.min(99, Math.round(part * 100))}%`);
      });
      return [...marks, { ...found, effect, place }];
    });
  const drop = (index: number) =>
    change("Preparing the preview…", async () => {
      await api.clip.unmark(item.id, index);
      return marks.filter((_, i) => i !== index);
    });
  function stop() {
    stopped.current = true;
    setBusy("Stopping…");
    void api.clip.stop();
  }

  function draw(e: React.PointerEvent) {
    if (!free || e.button !== 0) return;
    e.preventDefault();
    dialog.current!.focus();
    show(now);
    const at = pointIn(paper.current!, clip!);
    const [left, top] = at(e);
    let rect: Rect = { x: left, y: top, width: 0, height: 0 };
    const move = (event: PointerEvent) => {
      const [x, y] = at(event);
      rect = whole({ x: Math.min(x, left), y: Math.min(y, top), width: Math.abs(x - left), height: Math.abs(y - top) });
      setDrawn(rect);
    };
    follow(move, (done) => {
      if (done && Math.min(rect.width, rect.height) * scale >= 6) void add(rect);
      else setDrawn(null);
    });
  }

  const leave = () => (marks.length > 0 || busy ? setLeaving(true) : onClose());
  function onKey(e: React.KeyboardEvent) {
    const step = e.shiftKey ? Math.max(1, Math.round(count / total)) : 1;
    if (e.ctrlKey && e.key.toLowerCase() === "z") {
      e.preventDefault();
      if (free && marks.length > 0) void drop(marks.length - 1);
    } else if (ready && (e.key === "ArrowLeft" || e.key === "ArrowRight")) {
      e.preventDefault();
      show(now + (e.key === "ArrowLeft" ? -step : step));
    } else if (ready && e.key === " " && e.target === dialog.current) {
      e.preventDefault();
      toggle();
    }
  }

  const span = ({ first, moves }: Mark) => [times[first], times[first + moves.length]];
  const last = marks[marks.length - 1];
  const partly = last && last.moves.length < count;
  const percent = (time: number) => `${(time / total) * 100}%`;

  return (
    <dialog
      ref={dialog}
      className="editor retouch moving"
      tabIndex={-1}
      onClose={onClose}
      onCancel={(e) => {
        e.preventDefault();
        leave();
      }}
      onKeyDown={onKey}
    >
      <header>
        <h2>Retouch {item.name}</h2>
        <button className="quiet square" aria-label="Close" title="Close" onClick={leave}><Icon name="close" /></button>
      </header>

      <div className="controls">
        <Choice label="Tool" options={EFFECTS} value={effect} onChange={setEffect} />
        {marks.map((mark, i) => (
          <span key={i} className="mark">
            <button className="quiet" disabled={!free} title="Go there" onClick={() => show(mark.first)}>
              {mark.effect === "remove" ? "Removed" : "Blurred"} {span(mark).map(clock).join(" – ")}
            </button>
            <button className="quiet square" disabled={!free} aria-label="Bring it back" title="Bring it back" onClick={() => drop(i)}><Icon name="close" /></button>
          </span>
        ))}
        <div className="right">
          <button
            className="quiet"
            disabled={!draft}
            onPointerDown={() => {
              show(now);
              setComparing(true);
            }}
            onPointerUp={() => setComparing(false)}
            onPointerLeave={() => setComparing(false)}
            title="Hold to see the original"
          >
            Original
          </button>
          {buttons}
        </div>
      </div>

      <div className="stage" {...frame}>
        <div ref={paper} className={`paper ${busy ? "busy" : ""}`} style={{ width, height, cursor: busy ? "progress" : "crosshair" }} onPointerDown={draw}>
          {url && <video ref={original} src={url} muted />}
          {url && <video src={draft || url} {...events} style={{ opacity: comparing ? 0 : 1 }} />}
          {clip && !playing && !comparing && (
            <svg viewBox={`0 0 ${clip.width} ${clip.height}`}>
              {marks.map((mark, i) => now >= mark.first && now < mark.first + mark.moves.length && <polygon key={i} points={outline(mark, now)} />)}
              {drawn && <rect {...drawn} />}
            </svg>
          )}
        </div>
        {!ready && !error && <p className="note" role="status">Opening the clip…</p>}
      </div>

      <PlayButtons ready={ready} playing={playing} now={now} show={show} toggle={toggle} />

      <div className="timeline">
        <div ref={track} className="track" onPointerDown={(e) => ready && dragTime(e, track.current!, total, (time) => show(nearest(times, time)))}>
          <Filmstrip url={url} total={total} />
          {marks.map((mark, i) => {
            const [from, to] = span(mark);
            return <i key={i} className="span" style={{ left: percent(from), width: percent(to - from), top: `calc(100% - ${(i % 4) * 6 + 6}px)` }} />;
          })}
          <i className="head" style={{ left: percent(times[now]) }} />
        </div>
        <div className="times">
          <span>{clock(0)}</span>
          <b>{clock(times[now])}</b>
          <span>{clock(total)}</span>
        </div>
      </div>

      <footer>
        {leaving ? (
          <Leave onStay={() => setLeaving(false)} onLeave={onClose} />
        ) : (
          <>
            <div>
              {error ? (
                <p className="error" role="alert">{error}</p>
              ) : busy ? (
                <p role="status">{busy}</p>
              ) : partly ? (
                <p>Followed from {span(last).map(clock).join(" to ")}. If it comes back later, mark it there too.</p>
              ) : (
                <p>Draw a rectangle around a logo or text to {effect} it in the whole clip.</p>
              )}
              <p className="hint">
                {editorial ? "Shutterstock rejects editorial clips with anything removed or blurred." : "The original stays. The new clip goes to the Retouched folder next to it."}
              </p>
            </div>
            {busy.startsWith("Following") ? <button className="quiet" onClick={stop}>Stop</button> : <button className="quiet" onClick={leave}>Cancel</button>}
            <button
              className="primary"
              disabled={marks.length === 0 || !!busy}
              onClick={() => {
                saving.current = true;
                onClose();
                onSave();
              }}
            >
              Save as new clip
            </button>
          </>
        )}
      </footer>
    </dialog>
  );
}

/** Corners of a marked place in another frame. Whole numbers in a move are centers of pixels. */
function outline({ place, first, moves }: Mark, frame: number) {
  const [a, b, c, d, e, f] = moves[frame - first];
  const [left, top] = [place.x - 0.5, place.y - 0.5];
  const [right, bottom] = [left + place.width, top + place.height];
  return [[left, top], [right, top], [right, bottom], [left, bottom]]
    .map(([x, y]) => `${a * x + b * y + c + 0.5},${d * x + e * y + f + 0.5}`)
    .join(" ");
}
