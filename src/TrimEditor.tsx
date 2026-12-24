import { useCallback, useEffect, useRef, useState } from "react";
import { api, type Cuts } from "./api";
import { Icon } from "./Icons";
import type { Item } from "./item";
import { clock } from "./text";

/** Agencies take clips of 5 to 60 seconds. */
const LENGTH = { min: 5, max: 60 };
const PICTURES = 14;

type Props = { item: Item; part?: [number, number]; onClose: () => void; onTrim: (start: number, end: number) => void };

/** Full window with a player and a timeline. Positions are frame numbers, so nothing falls between frames. */
export function TrimEditor({ item, part, onClose, onTrim }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const video = useRef<HTMLVideoElement>(null);
  const track = useRef<HTMLDivElement>(null);
  const wanted = useRef<number | null>(null);
  const [cuts, setCuts] = useState<Cuts | null>(null);
  const [url, setUrl] = useState("");
  const [error, setError] = useState("");
  const [range, setRange] = useState<[number, number]>([0, 0]);
  const [now, setNow] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [exact, setExact] = useState(true);

  useEffect(() => {
    dialog.current?.showModal();
    // Otherwise the space bar would press the Close button.
    dialog.current?.focus();
    let current = true;
    let made = "";
    const fail = (e: unknown) => current && setError(String(e));
    api.cuts(item.id).then((found) => {
      if (!current) return;
      const last = found.frames.length - 1;
      const first = part ? found.frames.findIndex((time) => time >= part[0] - 0.001) : 0;
      const end = part ? found.frames.filter((time) => time <= part[1] + 0.001).length - 1 : last;
      setCuts(found);
      setRange(first >= 0 && end > first ? [first, end] : [0, last]);
      setNow(Math.max(0, first));
    }, fail);
    api.playable(item.id).then((bytes) => {
      if (!current) return;
      made = URL.createObjectURL(new Blob([bytes], { type: "video/mp4" }));
      setUrl(made);
    }, fail);
    return () => {
      current = false;
      if (made) URL.revokeObjectURL(made);
    };
  }, [item.id, part]);

  const frames = cuts?.frames ?? [0, item.info!.duration];
  const count = frames.length - 1;
  const total = frames[count];
  const [first, end] = exact || !cuts ? range : withoutEncoding(cuts, range);
  const length = frames[end] - frames[first];
  const whole = first === 0 && end === count;
  const ready = !!cuts && !!url;

  /** Shows a frame. While one is loading, only the newest request waits. */
  const seek = useCallback((frame: number) => {
    const player = video.current;
    // The middle of a frame, because its very start can round down to the one before.
    const time = (frames[frame] + frames[Math.min(frame + 1, count)]) / 2;
    setNow(frame);
    if (!player) return;
    if (player.seeking) wanted.current = time;
    else player.currentTime = time;
  }, [frames, count]);
  const show = (frame: number) => {
    video.current?.pause();
    seek(clamp(frame, 0, count - 1));
  };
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
  const toggle = () => {
    const player = video.current;
    if (!player || !ready) return;
    if (!player.paused) return player.pause();
    if (now < first || now >= end - 1) seek(first);
    player.play().catch((e) => setError(String(e)));
  };

  // While playing, the line follows the picture and stops at the end of the selection.
  useEffect(() => {
    if (!playing) return;
    let id = 0;
    const tick = () => {
      const player = video.current!;
      if (!player.seeking) {
        const frame = frameAt(frames, player.currentTime);
        if (frame >= end - 1) {
          player.pause();
          seek(end - 1);
          return;
        }
        setNow(frame);
      }
      id = requestAnimationFrame(tick);
    };
    id = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(id);
  }, [playing, frames, end, seek]);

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

  /** Follows the pointer until the button is released. */
  function drag(e: React.PointerEvent, move: (frame: number) => void) {
    if (!ready || e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    (e.currentTarget as HTMLElement).focus();
    const box = track.current!.getBoundingClientRect();
    const at = (x: number) => move(nearest(frames, ((x - box.left) / box.width) * total));
    const onMove = (event: PointerEvent) => at(event.clientX);
    const stop = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", stop);
      window.removeEventListener("pointercancel", stop);
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", stop);
    window.addEventListener("pointercancel", stop);
    if (e.currentTarget === track.current) at(e.clientX);
  }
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
  const handle = (name: string, frame: number, places: number[], move: (frame: number) => void) => (
    <div
      className={`handle ${name.toLowerCase()}`}
      role="slider"
      tabIndex={0}
      aria-label={name}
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
        <h2>Trim {item.name}</h2>
        <button className="quiet square" aria-label="Close" title="Close" onClick={onClose}><Icon name="close" /></button>
      </header>

      <div className="stage" onClick={toggle}>
        {url ? (
          <video
            ref={video}
            src={url}
            onPlay={() => setPlaying(true)}
            onPause={() => setPlaying(false)}
            onLoadedData={() => seek(now)}
            onSeeked={() => {
              if (wanted.current === null) return;
              video.current!.currentTime = wanted.current;
              wanted.current = null;
            }}
          />
        ) : (
          item.thumb && <img src={item.thumb} alt="" />
        )}
        {error ? <p className="note error" role="alert">{error}</p> : !ready && <p className="note" role="status">Preparing the preview…</p>}
      </div>

      <div className="controls">
        <button disabled={!ready} onClick={() => setStart(now)} title="I">Start here</button>
        <div>
          <button className="quiet square" disabled={!ready} aria-label="Previous frame" title="Previous frame (←)" onClick={() => show(now - 1)}><Icon name="back" /></button>
          <button className="square" disabled={!ready} aria-label={playing ? "Pause" : "Play"} title="Space" onClick={toggle}><Icon name={playing ? "pause" : "play"} /></button>
          <button className="quiet square" disabled={!ready} aria-label="Next frame" title="Next frame (→)" onClick={() => show(now + 1)}><Icon name="forward" /></button>
        </div>
        <button disabled={!ready} onClick={() => setEnd(now + 1)} title="O">End here</button>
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
            {length.toFixed(1)} s selected
            {length < LENGTH.min && <span className="over"> Agencies want at least {LENGTH.min} s.</span>}
            {length > LENGTH.max && <span className="over"> Agencies take up to {LENGTH.max} s.</span>}
          </p>
          <label className="lossless">
            <input type="checkbox" checked={!exact} disabled={!ready} onChange={(e) => setExact(!e.target.checked)} />
            Keep the original compression <span className="hint">start and end jump to the nearest possible place</span>
          </label>
        </div>
        <button className="quiet" onClick={onClose}>Cancel</button>
        <button
          className="primary"
          disabled={!ready || whole}
          onClick={() => {
            onClose();
            onTrim(frames[first], frames[end]);
          }}
        >
          Save as new clip
        </button>
      </footer>
    </dialog>
  );
}

/** Small pictures along the timeline, taken from the same copy that plays above. */
function Filmstrip({ url, total }: { url: string; total: number }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    if (!url) return;
    const source = document.createElement("video");
    source.muted = true;
    source.preload = "auto";
    let index = 0;
    const next = () => (source.currentTime = ((index + 0.5) / PICTURES) * total);
    source.onloadeddata = next;
    source.onseeked = () => {
      const { width, height } = canvas.current!;
      const cell = width / PICTURES;
      const scale = Math.max(cell / source.videoWidth, height / source.videoHeight);
      const [w, h] = [cell / scale, height / scale];
      canvas.current!
        .getContext("2d")!
        .drawImage(source, (source.videoWidth - w) / 2, (source.videoHeight - h) / 2, w, h, index * cell, 0, cell, height);
      index += 1;
      if (index < PICTURES) next();
    };
    source.src = url;
    return () => {
      source.onloadeddata = source.onseeked = null;
      source.removeAttribute("src");
      source.load();
    };
  }, [url, total]);
  return <canvas ref={canvas} width={1680} height={112} />;
}

const clamp = (value: number, min: number, max: number) => Math.min(max, Math.max(min, value));

/** The frame visible at a time. */
function frameAt(frames: number[], time: number) {
  let [low, high] = [0, frames.length - 1];
  while (high - low > 1) {
    const middle = (low + high) >> 1;
    if (frames[middle] <= time) low = middle;
    else high = middle;
  }
  return low;
}

function nearest(frames: number[], time: number) {
  const low = frameAt(frames, time);
  return time - frames[low] > frames[low + 1] - time ? low + 1 : low;
}

/** The largest part inside the selection that needs no compressing, or else the smallest one around its start. */
function withoutEncoding(cuts: Cuts, [first, end]: [number, number]): [number, number] {
  const { frames, starts, ends } = cuts;
  const from = starts.find((time) => time >= frames[first] - 0.001 && time < frames[end]) ?? starts.filter((time) => time <= frames[first]).pop() ?? starts[0];
  const to = ends.filter((time) => time <= frames[end] + 0.001 && time > from).pop() ?? ends.find((time) => time > from)!;
  return [nearest(frames, from), nearest(frames, to)];
}
