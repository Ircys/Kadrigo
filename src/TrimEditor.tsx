import { useEffect, useRef, useState } from "react";
import { api, type Changes, type Cuts } from "./api";
import { Icon } from "./Icons";
import type { Item } from "./item";
import { number, said, t } from "./language";
import { clamp, dragTime, Filmstrip, nearest, PlayButtons, usePlayable, usePlayer } from "./player";
import { Angle, growth, levelled } from "./straighten";
import { clock } from "./text";
import { follow, pointIn } from "./zoom";

/** Agencies take clips of 5 to 60 seconds. */
const LENGTH = { min: 5, max: 60 };

type Props = { item: Item; part?: [number, number]; onClose: () => void; onTrim: (start: number, end: number, changes: Changes) => void; onFrame: (at: number, degrees: number) => void };

/** Slower than this, a clip does not look smooth any more. */
const LEAST_FPS = 23.9;

/** Full window with a player and a timeline. Positions are frame numbers, so nothing falls between frames. */
export function TrimEditor({ item, part, onClose, onTrim, onFrame }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const track = useRef<HTMLDivElement>(null);
  const place = useRef(0);
  const [cuts, setCuts] = useState<Cuts | null>(null);
  const [error, setError] = useState("");
  const url = usePlayable(item.id, setError);
  const [range, setRange] = useState<[number, number]>([0, 0]);
  const [keep, setKeep] = useState(false);
  const [steady, setSteady] = useState(false);
  const [angle, setAngle] = useState(0);
  const [line, setLine] = useState<number[] | null>(null);
  const drawn = useRef(false);
  const picture = useRef<HTMLDivElement>(null);
  const [slower, setSlower] = useState(1);
  const speeds = [2, 4, 8].filter((times) => item.info!.fps / times >= LEAST_FPS);
  /** Any frame can be the first one. */
  const exact = steady || angle !== 0 || !keep;

  useEffect(() => {
    dialog.current?.showModal();
    // Otherwise the space bar would press the Close button.
    dialog.current?.focus();
    let current = true;
    api.cuts(item.id).then((found) => {
      if (!current) return;
      const last = found.frames.length - 1;
      const first = part ? found.frames.findIndex((time) => time >= part[0] - 0.001) : 0;
      const end = part ? found.frames.filter((time) => time <= part[1] + 0.001).length - 1 : last;
      setCuts(found);
      setRange(first >= 0 && end > first ? [first, end] : [0, last]);
      place.current = Math.max(0, first);
    }, (e) => current && setError(String(e)));
    return () => {
      current = false;
    };
  }, [item.id, part]);

  const frames = cuts?.frames ?? [0, item.info!.duration];
  const count = frames.length - 1;
  const total = frames[count];
  const [first, end] = exact || !cuts ? range : withoutEncoding(cuts, range);
  const length = frames[end] - frames[first];
  const whole = first === 0 && end === count;
  const ready = !!cuts && !!url;

  const { video, now, playing, seek, show, toggle, events } = usePlayer(frames, first, end, setError);
  useEffect(() => {
    if (video.current) Object.assign(video.current, { defaultPlaybackRate: 1 / slower, playbackRate: 1 / slower, muted: slower > 1 });
  }, [video, slower, url]);
  // Once the frames are known, it goes to the start of the selection.
  useEffect(() => {
    if (cuts) seek(place.current);
  }, [cuts, seek]);
  const setStart = (frame: number) => {
    const next: [number, number] = [clamp(frame, 0, end - 1), range[1]];
    setRange(next);
    show(exact ? next[0] : withoutEncoding(cuts!, next)[0]);
  };
  /** `frame` is the first one that is left out. */
  const setEnd = (frame: number) => {
    const next: [number, number] = [range[0], clamp(frame, first + 1, count)];
    setRange(next);
    show((exact ? next[1] : withoutEncoding(cuts!, next)[1]) - 1);
  };
  function onKey(e: React.KeyboardEvent) {
    if (!ready) return;
    const step = e.shiftKey ? Math.max(1, Math.round(count / total)) : 1;
    const target = e.target as HTMLElement;
    const act: Record<string, () => void> = {
      ArrowLeft: () => show(now - step),
      ArrowRight: () => show(now + step),
      i: () => setStart(now),
      o: () => setEnd(now + 1),
    };
    if (!target.closest("header, footer")) act[" "] = toggle;
    const run = act[e.key.length === 1 ? e.key.toLowerCase() : e.key];
    if (!run) return;
    e.preventDefault();
    run();
  }

  /** A line along the horizon. A short one is a click, which plays the clip. */
  function draw(e: React.PointerEvent) {
    drawn.current = false;
    const box = picture.current;
    if (!ready || !box || e.button !== 0) return;
    const at = pointIn(box, { width: box.clientWidth, height: box.clientHeight });
    const from = at(e);
    let to = from;
    follow((event) => {
      to = at(event);
      if (!drawn.current && Math.hypot(to[0] - from[0], to[1] - from[1]) < 20) return;
      drawn.current = true;
      video.current?.pause();
      setLine([...from, ...to]);
    }, (done) => {
      setLine(null);
      if (done && drawn.current) setAngle((now) => levelled(now, from, to));
    });
  }

  const drag = (e: React.PointerEvent, move: (frame: number) => void) => {
    if (ready) dragTime(e, track.current!, total, (time) => move(nearest(frames, time)));
  };
  /** Without compressing, the arrows go from one allowed place to the next. */
  const handleKeys = (frame: number, places: number[], move: (frame: number) => void) => (e: React.KeyboardEvent) => {
    if (!ready || (e.key !== "ArrowLeft" && e.key !== "ArrowRight")) return;
    e.preventDefault();
    e.stopPropagation();
    const left = e.key === "ArrowLeft";
    if (!exact) {
      const allowed = places.map((time) => nearest(frames, time));
      return move((left ? allowed.filter((place) => place < frame).pop() : allowed.find((place) => place > frame)) ?? frame);
    }
    const step = e.shiftKey ? Math.max(1, Math.round(count / total)) : 1;
    move(frame + (left ? -step : step));
  };

  const percent = (frame: number) => `${(frames[frame] / total) * 100}%`;
  const handle = (name: "Start" | "End", frame: number, places: number[], move: (frame: number) => void) => (
    <div
      className={`handle ${name.toLowerCase()}`}
      role="slider"
      tabIndex={0}
      aria-label={t(name)}
      aria-valuemin={0}
      aria-valuemax={total}
      aria-valuenow={frames[frame]}
      aria-valuetext={clock(frames[frame])}
      style={{ left: percent(frame) }}
      onPointerDown={(e) => drag(e, move)}
      onKeyDown={handleKeys(frame, places, move)}
    />
  );

  return (
    <dialog ref={dialog} className="editor" tabIndex={-1} onClose={onClose} onKeyDown={onKey}>
      <header>
        <h2>{t("Trim {name}", { name: item.name })}</h2>
        <button className="quiet square" aria-label={t("Close")} title={t("Close")} onClick={onClose}><Icon name="close" /></button>
      </header>

      <div className="stage screen" onPointerDown={draw} onClick={() => ready && !drawn.current && toggle()}>
        {url ? (
          <div ref={picture} className="picture" style={{ "--ratio": item.info!.width / item.info!.height } as React.CSSProperties}>
            <video src={url} {...events} style={{ transform: `rotate(${angle}deg) scale(${growth(item.info!, angle)})` }} />
            <i className="grid" />
            {line && <svg><line x1={line[0]} y1={line[1]} x2={line[2]} y2={line[3]} /></svg>}
          </div>
        ) : (
          item.thumb && <img src={item.thumb} alt="" />
        )}
        {error ? <p className="note error" role="alert">{said(error)}</p> : !ready && <p className="note" role="status">{t("Preparing the preview…")}</p>}
      </div>

      <div className="controls">
        <button disabled={!ready} onClick={() => setStart(now)} title={t("I")}>{t("Start here")}</button>
        <PlayButtons ready={ready} playing={playing} now={now} show={show} toggle={toggle} />
        <button disabled={!ready} onClick={() => setEnd(now + 1)} title={t("O")}>{t("End here")}</button>
      </div>

      <div className="timeline">
        <div ref={track} className="track" onPointerDown={(e) => drag(e, show)}>
          <Filmstrip url={url} total={total} />
          <i className="cut" style={{ left: 0, width: percent(first) }} />
          <i className="cut" style={{ left: percent(end), right: 0 }} />
          <i className="chosen" style={{ left: percent(first), width: `${(length / total) * 100}%` }} />
          {handle("Start", first, cuts?.starts ?? [], setStart)}
          {handle("End", end, cuts?.ends ?? [], setEnd)}
          <i className="head" style={{ left: percent(now) }} />
        </div>
        <div className="times">
          <span>{clock(frames[first])}</span>
          <b>{clock(frames[now] ?? 0)}</b>
          <span>{clock(frames[end])}</span>
        </div>
      </div>

      <footer>
        <div>
          <p>
            {t("Selected: {time} s", { time: number(length, 1, 1) })}
            {slower > 1 && t(", {time} s in slow motion without sound", { time: number(length * slower, 1, 1) })}
            {length * slower < LENGTH.min && <span className="over"> {t("Agencies need at least {n} s.", { n: LENGTH.min })}</span>}
            {length * slower > LENGTH.max && <span className="over"> {t("Agencies accept up to {n} s.", { n: LENGTH.max })}</span>}
          </p>
          <div className="options">
            <label>
              <input type="checkbox" checked={!exact} disabled={!ready || steady || angle !== 0} onChange={(e) => setKeep(e.target.checked)} />
              {t("Do not recompress")} <span className="hint">{t("the start and end snap to the nearest possible points")}</span>
            </label>
            <label>
              <input type="checkbox" checked={steady} disabled={!ready} onChange={(e) => setSteady(e.target.checked)} />
              {t("Stabilize")} <span className="hint">{t("crops the edges slightly, takes a few minutes in 4K")}</span>
            </label>
            <div>
              <Angle label={t("Straighten")} value={angle} disabled={!ready} onChange={setAngle} />
              <span className="hint">{t("or draw a line along the horizon")}</span>
            </div>
            {speeds.length > 0 && (
              <label>
                {t("Speed")}
                <select value={slower} disabled={!ready} onChange={(e) => setSlower(Number(e.target.value))}>
                  <option value={1}>{t("Normal")}</option>
                  {speeds.map((times) => (
                    <option key={times} value={times}>{t("{n}× slower, {fps} fps", { n: times, fps: Math.round(item.info!.fps / times) })}</option>
                  ))}
                </select>
              </label>
            )}
          </div>
        </div>
        <button className="quiet" onClick={onClose}>{t("Cancel")}</button>
        <button
          disabled={!ready}
          onClick={() => {
            onClose();
            onFrame(frames[now], angle);
          }}
        >
          {t("Save frame as photo")}
        </button>
        <button
          className="primary"
          disabled={!ready || (whole && !steady && !angle && slower === 1)}
          onClick={() => {
            onClose();
            onTrim(frames[first], frames[end], { steady, degrees: angle, slower });
          }}
        >
          {t("Save as new clip")}
        </button>
      </footer>
    </dialog>
  );
}

/** The largest part inside the selection that needs no compressing, or else the smallest one around its start. */
function withoutEncoding(cuts: Cuts, [first, end]: [number, number]): [number, number] {
  const { frames, starts, ends } = cuts;
  const from = starts.find((time) => time >= frames[first] - 0.001 && time < frames[end]) ?? starts.filter((time) => time <= frames[first]).pop() ?? starts[0];
  const to = ends.filter((time) => time <= frames[end] + 0.001 && time > from).pop() ?? ends.find((time) => time > from)!;
  return [nearest(frames, from), nearest(frames, to)];
}
