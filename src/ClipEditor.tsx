import { useEffect, useRef, useState } from "react";
import { api, type Effect, type Followed, type Rect, type Spot } from "./api";
import { Icon } from "./Icons";
import { said, t } from "./language";
import type { Item } from "./item";
import { dragTime, Filmstrip, nearest, PlayButtons, usePlayable, usePlayer } from "./player";
import { Choice, Leave, whole } from "./RetouchEditor";
import { type Found, plain, Spots } from "./Spots";
import { clock } from "./text";
import { follow, pointIn, useZoom } from "./zoom";

/** Something followed through the clip, or spots of dust, which stay in one place. */
type Place = Followed & { effect: Effect; place: Rect };
type Mark = Place | { effect: "dust"; spots: Spot[] };
type Clip = { width: number; height: number; frames: number[] };
type Props = { item: Item; editorial: boolean; onClose: () => void; onSave: () => void };

const TOOLS = [["remove", t("Remove")], ["blur", t("Blur")], ["dust", t("Dust")]] as const;

const FOLLOWING = t("Following the selected area through the clip…");
const LOOKING = t("Looking for dust…");
const CLEANING = t("Removing the spots…");

/** Full window for one clip: a rectangle drawn on one frame follows the thing under it through the others. */
export function ClipEditor({ item, editorial, onClose, onSave }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const track = useRef<HTMLDivElement>(null);
  const original = useRef<HTMLVideoElement>(null);
  const saving = useRef(false);
  const stopped = useRef(false);
  const [clip, setClip] = useState<Clip | null>(null);
  const [tool, setTool] = useState<Effect | "dust">("remove");
  const [marks, setMarks] = useState<Mark[]>([]);
  /** Spots that dust on the sensor could have left. `null` until the clip is searched. */
  const [spots, setSpots] = useState<Found[] | null>(null);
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

  const cleaned = marks.flatMap((mark) => (mark.effect === "dust" ? mark.spots : []));
  const left = (spots ?? []).filter((spot) => !cleaned.some((one) => one.x === spot.x && one.y === spot.y));
  const dust = left.filter((spot) => !spot.stays);

  const percentIn = (label: string) => (part: number) => {
    if (!stopped.current) setBusy(`${label} ${Math.min(99, Math.round(part * 100))}%`);
  };
  async function pick(next: Effect | "dust") {
    setTool(next);
    if (next !== "dust" || spots) return;
    stopped.current = false;
    setError("");
    setBusy(LOOKING);
    try {
      setSpots(await api.clip.dust(item.id, percentIn(LOOKING)));
    } catch (e) {
      if (!stopped.current) setError(String(e));
      setTool("remove");
    }
    setBusy("");
  }

  /** Changes the marks and shows the clip with them. */
  async function change(label: string, make: () => Promise<Mark[]>) {
    stopped.current = false;
    setError("");
    setBusy(label);
    try {
      const next = await make();
      setMarks(next);
      setBusy(t("Preparing the preview…"));
      setDraft(next.length > 0 ? URL.createObjectURL(new Blob([await api.clip.draft(item.id)], { type: "video/mp4" })) : "");
    } catch (e) {
      if (!stopped.current) setError(String(e));
    }
    setBusy("");
    setDrawn(null);
  }
  function add(place: Rect) {
    if (tool === "dust") {
      // The soft edge of a spot ends a little farther than its radius.
      const radius = Math.max(place.width, place.height) / 2.6;
      setSpots([...(spots ?? []), { x: place.x + place.width / 2, y: place.y + place.height / 2, radius }]);
      setDrawn(null);
      return;
    }
    void change(FOLLOWING, async () => {
      const found = await api.clip.mark(item.id, tool, now, place, percentIn(FOLLOWING));
      return [...marks, { ...found, effect: tool, place }];
    });
  }
  const clean = () =>
    change(CLEANING, async () => {
      await api.clip.clean(item.id, plain(dust), percentIn(CLEANING));
      return [...marks, { effect: "dust", spots: dust }];
    });
  const drop = (index: number) =>
    change(t("Preparing the preview…"), async () => {
      await api.clip.unmark(item.id, index);
      return marks.filter((_, i) => i !== index);
    });
  function stop() {
    stopped.current = true;
    setBusy(t("Stopping…"));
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
      if (done && Math.min(rect.width, rect.height) * scale >= 6) add(rect);
      else setDrawn(null);
    });
  }

  const leave = () => (marks.length > 0 || busy ? setLeaving(true) : onClose());
  function onKey(e: React.KeyboardEvent) {
    const step = e.shiftKey ? Math.max(1, Math.round(count / total)) : 1;
    if (e.key === "Escape") {
      // The browser lets a page stop only the first Escape, and the second one would throw the work away.
      e.preventDefault();
      leave();
    } else if (e.ctrlKey && e.key.toLowerCase() === "z") {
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

  const span = ({ first, moves }: Place) => [times[first], times[first + moves.length]];
  const last = marks[marks.length - 1];
  const partly = last && last.effect !== "dust" && last.moves.length < count;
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
        <h2>{t("Retouch {name}", { name: item.name })}</h2>
        <button className="quiet square" aria-label={t("Close")} title={t("Close")} onClick={leave}><Icon name="close" /></button>
      </header>

      <div className="controls">
        <Choice label={t("Tool")} options={TOOLS} value={tool} onChange={(next) => !busy && void pick(next)} />
        {tool === "dust" && dust.length > 0 && <button disabled={!free} onClick={clean}>{t("Remove {n} {n:spot|spots}", { n: dust.length })}</button>}
        {marks.map((mark, i) => (
          <span key={i} className="mark">
            {mark.effect === "dust" ? (
              <span>{t("Removed {n} {n:spot|spots}", { n: mark.spots.length })}</span>
            ) : (
              <button className="quiet" disabled={!free} title={t("Go there")} onClick={() => show(mark.first)}>
                {mark.effect === "remove" ? t("Removed") : t("Blurred")} {span(mark).map(clock).join(" – ")}
              </button>
            )}
            <button className="quiet square" disabled={!free} aria-label={t("Undo this change")} title={t("Undo this change")} onClick={() => drop(i)}><Icon name="close" /></button>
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
            title={t("Hold to see the original")}
          >
            {t("Original")}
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
              {marks.map((mark, i) => mark.effect !== "dust" && now >= mark.first && now < mark.first + mark.moves.length && <polygon key={i} points={outline(mark, now)} />)}
              {drawn && <rect {...drawn} />}
            </svg>
          )}
          {clip && !playing && !comparing && tool === "dust" && (
            <Spots
              spots={left}
              size={clip}
              disabled={!free}
              onClick={(spot) => setSpots(spots!.map((one) => (one === spot ? { ...one, stays: !one.stays } : one)))}
            />
          )}
        </div>
        {!ready && !error && <p className="note" role="status">{t("Opening the clip…")}</p>}
      </div>

      <PlayButtons ready={ready} playing={playing} now={now} show={show} toggle={toggle} />

      <div className="timeline">
        <div ref={track} className="track" onPointerDown={(e) => ready && dragTime(e, track.current!, total, (time) => show(nearest(times, time)))}>
          <Filmstrip url={url} total={total} />
          {marks.map((mark, i) => {
            const [from, to] = mark.effect === "dust" ? [0, total] : span(mark);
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
                <p className="error" role="alert">{said(error)}</p>
              ) : busy ? (
                <p role="status">{busy}</p>
              ) : partly ? (
                <p>{t("Done from {start} to {end}. If the object appears again later, mark it there too.", { start: clock(span(last)[0]), end: clock(span(last)[1]) })}</p>
              ) : tool === "dust" ? (
                <p>{dustHint(left.length, cleaned.length)}</p>
              ) : (
                <p>{tool === "blur" ? t("Draw a rectangle around a logo or text to blur it in the whole clip.") : t("Draw a rectangle around a logo or text to remove it from the whole clip.")}</p>
              )}
              <p className="hint">
                {editorial ? t("Shutterstock does not accept retouched editorial clips.") : t("The original stays unchanged. The new clip is saved in the Retouched folder.")}
              </p>
            </div>
            {busy.includes("%") ? <button className="quiet" onClick={stop}>{t("Stop")}</button> : <button className="quiet" onClick={leave}>{t("Cancel")}</button>}
            <button
              className="primary"
              disabled={marks.length === 0 || !!busy}
              onClick={() => {
                saving.current = true;
                onClose();
                onSave();
              }}
            >
              {t("Save as new clip")}
            </button>
          </>
        )}
      </footer>
    </dialog>
  );
}

function dustHint(found: number, cleaned: number) {
  if (found > 0) return t("Found {n} {n:dark spot|dark spots}. Click a spot to keep it, or draw a rectangle to add another.", { n: found });
  return `${cleaned > 0 ? t("The dust has been removed.") : t("No dust found.")} ${t("Draw a rectangle around a spot to add it.")}`;
}

/** Corners of a marked place in another frame. Whole numbers in a move are centers of pixels. */
function outline({ place, first, moves }: Place, frame: number) {
  const [a, b, c, d, e, f] = moves[frame - first];
  const [left, top] = [place.x - 0.5, place.y - 0.5];
  const [right, bottom] = [left + place.width, top + place.height];
  return [[left, top], [right, top], [right, bottom], [left, bottom]]
    .map(([x, y]) => `${a * x + b * y + c + 0.5},${d * x + e * y + f + 0.5}`)
    .join(" ");
}
