import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { api } from "./api";
import { Icon } from "./Icons";
import { t } from "./language";

const PICTURES = 14;

/** Stops loading a clip. Otherwise the player goes on after it is gone, from an address that no longer works. */
function release(player: HTMLVideoElement) {
  player.removeAttribute("src");
  player.load();
}

/** Address of a small copy of the clip that plays in every window. Empty until it is ready. */
export function usePlayable(id: number, onError: (message: string) => void) {
  const [url, setUrl] = useState("");
  const report = useRef(onError);
  useEffect(() => {
    let current = true;
    let made = "";
    api.playable(id).then((bytes) => {
      if (!current) return;
      made = URL.createObjectURL(new Blob([bytes], { type: "video/mp4" }));
      setUrl(made);
    }, (e) => current && report.current(String(e)));
    return () => {
      current = false;
      if (made) URL.revokeObjectURL(made);
    };
  }, [id]);
  return url;
}

/**
 * A video moved by frame numbers, so nothing falls between frames. `frames` holds the time of each frame and
 * the end of the last one. It plays from `first` to `end`, which is the first frame left out.
 */
export function usePlayer(frames: number[], first: number, end: number, onError: (message: string) => void) {
  const video = useRef<HTMLVideoElement>(null);
  const wanted = useRef<number | null>(null);
  const [now, setNow] = useState(0);
  const [playing, setPlaying] = useState(false);
  const count = frames.length - 1;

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
  const toggle = () => {
    const player = video.current;
    if (!player) return;
    if (!player.paused) return player.pause();
    if (now < first || now >= end - 1) seek(first);
    player.play().catch((e) => onError(String(e)));
  };

  // While playing, the number follows the picture and stops at the end.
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

  const hold = useCallback((player: HTMLVideoElement) => {
    video.current = player;
    return () => {
      video.current = null;
      release(player);
    };
  }, []);
  const events = {
    ref: hold,
    onPlay: () => setPlaying(true),
    onPause: () => setPlaying(false),
    onLoadedData: () => seek(now),
    onSeeked: () => {
      if (wanted.current === null) return;
      video.current!.currentTime = wanted.current;
      wanted.current = null;
    },
  };
  return { video, now, playing, seek, show, toggle, events };
}

type Buttons = { ready: boolean; playing: boolean; now: number; show: (frame: number) => void; toggle: () => void };

export function PlayButtons({ ready, playing, now, show, toggle }: Buttons) {
  return (
    <div className="play">
      <button className="quiet square" disabled={!ready} aria-label={t("Previous frame")} title={t("Previous frame (←)")} onClick={() => show(now - 1)}><Icon name="back" /></button>
      <button className="square" disabled={!ready} aria-label={playing ? t("Pause") : t("Play")} title={t("Space")} onClick={toggle}><Icon name={playing ? "pause" : "play"} /></button>
      <button className="quiet square" disabled={!ready} aria-label={t("Next frame")} title={t("Next frame (→)")} onClick={() => show(now + 1)}><Icon name="forward" /></button>
    </div>
  );
}

/** Small pictures along the timeline, taken from the same copy that plays above. */
export function Filmstrip({ url, total }: { url: string; total: number }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  // Before the address stops working, which happens in an ordinary effect.
  useLayoutEffect(() => {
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
      release(source);
    };
  }, [url, total]);
  return <canvas ref={canvas} width={1680} height={112} />;
}

/** Calls `move` with the time under the pointer until the button is released. */
export function dragTime(e: React.PointerEvent, track: HTMLElement, total: number, move: (time: number) => void) {
  if (e.button !== 0) return;
  e.preventDefault();
  e.stopPropagation();
  (e.currentTarget as HTMLElement).focus();
  const box = track.getBoundingClientRect();
  const at = (x: number) => move(((x - box.left) / box.width) * total);
  const onMove = (event: PointerEvent) => at(event.clientX);
  const stop = () => {
    window.removeEventListener("pointermove", onMove);
    window.removeEventListener("pointerup", stop);
    window.removeEventListener("pointercancel", stop);
  };
  window.addEventListener("pointermove", onMove);
  window.addEventListener("pointerup", stop);
  window.addEventListener("pointercancel", stop);
  if (e.currentTarget === track) at(e.clientX);
}

export const clamp = (value: number, min: number, max: number) => Math.min(max, Math.max(min, value));

/** The frame visible at a time. */
export function frameAt(frames: number[], time: number) {
  let [low, high] = [0, frames.length - 1];
  while (high - low > 1) {
    const middle = (low + high) >> 1;
    if (frames[middle] <= time) low = middle;
    else high = middle;
  }
  return low;
}

export function nearest(frames: number[], time: number) {
  const low = frameAt(frames, time);
  return time - frames[low] > frames[low + 1] - time ? low + 1 : low;
}
