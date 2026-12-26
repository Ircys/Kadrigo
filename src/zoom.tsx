import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { Icon } from "./Icons";
import { t } from "./language";

const MAX = 12;

/** Fits a picture into a window with scroll bars and zooms it with Ctrl and the wheel. */
export function useZoom(size: { width: number; height: number } | null) {
  const stage = useRef<HTMLDivElement>(null);
  const paper = useRef<HTMLDivElement>(null);
  const anchor = useRef<{ x: number; y: number; left: number; top: number } | null>(null);
  const [room, setRoom] = useState({ width: 1, height: 1 });
  const [zoom, setZoom] = useState(1);

  useEffect(() => {
    const watcher = new ResizeObserver(() => {
      const box = stage.current;
      if (box) setRoom({ width: box.clientWidth, height: box.clientHeight });
    });
    watcher.observe(stage.current!);
    return () => watcher.disconnect();
  }, []);

  // The whole picture fits at zoom 1.
  const scale = size ? Math.min(room.width / size.width, room.height / size.height) * zoom : 0;
  const [width, height] = [(size?.width ?? 0) * scale, (size?.height ?? 0) * scale];

  /** Zooms so that the point under the pointer, or the middle, stays where it is. */
  const zoomBy = useCallback((factor: number, at?: { clientX: number; clientY: number }) => {
    const box = stage.current!.getBoundingClientRect();
    const page = paper.current!.getBoundingClientRect();
    const [left, top] = at ? [at.clientX - box.left, at.clientY - box.top] : [box.width / 2, box.height / 2];
    anchor.current = { x: (left + box.left - page.left) / page.width, y: (top + box.top - page.top) / page.height, left, top };
    setZoom((z) => Math.min(MAX, Math.max(1, z * factor)));
  }, []);
  useLayoutEffect(() => {
    const point = anchor.current;
    if (!point) return;
    anchor.current = null;
    stage.current!.scrollTo(point.x * width - point.left, point.y * height - point.top);
  }, [width, height]);
  useEffect(() => {
    const box = stage.current!;
    // React listens passively, and then the whole window would zoom.
    const wheel = (e: WheelEvent) => {
      if (!e.ctrlKey) return;
      e.preventDefault();
      zoomBy(e.deltaY < 0 ? 1.25 : 0.8, e);
    };
    box.addEventListener("wheel", wheel, { passive: false });
    return () => box.removeEventListener("wheel", wheel);
  }, [zoomBy]);

  const buttons = (
    <>
      <button className="quiet square" disabled={zoom <= 1} aria-label={t("Zoom out")} title={t("Ctrl + wheel")} onClick={() => zoomBy(1 / 1.5)}><Icon name="minus" /></button>
      <button className="quiet square" disabled={zoom >= MAX} aria-label={t("Zoom in")} title={t("Ctrl + wheel")} onClick={() => zoomBy(1.5)}><Icon name="plus" /></button>
    </>
  );
  const frame = { ref: stage, style: { overflow: zoom > 1 ? "auto" : "hidden" } as const };
  return { frame, paper, scale, width, height, buttons };
}

/** Turns pointer positions into pixels of a picture `size` large that is drawn inside `element`. */
export function pointIn(element: HTMLElement, size: { width: number; height: number }) {
  const box = element.getBoundingClientRect();
  return (e: { clientX: number; clientY: number }): [number, number] => [
    Math.min(size.width, Math.max(0, ((e.clientX - box.left) / box.width) * size.width)),
    Math.min(size.height, Math.max(0, ((e.clientY - box.top) / box.height) * size.height)),
  ];
}

/** Follows the pointer until the button is released. `done` is true when it was not interrupted. */
export function follow(onMove: (e: PointerEvent) => void, onEnd: (done: boolean) => void) {
  const stop = (e: PointerEvent) => {
    window.removeEventListener("pointermove", onMove);
    window.removeEventListener("pointerup", stop);
    window.removeEventListener("pointercancel", stop);
    onEnd(e.type === "pointerup");
  };
  window.addEventListener("pointermove", onMove);
  window.addEventListener("pointerup", stop);
  window.addEventListener("pointercancel", stop);
}
