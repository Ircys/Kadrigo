import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { api, type Area, type Effect, type Rect } from "./api";
import { Icon } from "./Icons";
import type { Item } from "./item";

type Tool = Effect | "crop";
type Point = [number, number];
type Props = { item: Item; editorial: boolean; onClose: () => void; onSave: (crop: Rect | null) => void };

const TOOLS = [["remove", "Remove"], ["blur", "Blur"], ["crop", "Crop"]] as const;
const SHAPES = [["brush", "Brush"], ["box", "Rectangle"]] as const;
const BRUSH = { min: 4, max: 60, step: 4 };
const MAX_ZOOM = 12;
const MIN_PIXELS = 4e6;

/** Full window for one photo: mark a place, and it is removed or blurred at once. */
export function RetouchEditor({ item, editorial, onClose, onSave }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const picture = useRef<HTMLCanvasElement>(null);
  const before = useRef<HTMLCanvasElement>(null);
  const marks = useRef<HTMLCanvasElement>(null);
  const saving = useRef(false);
  const anchor = useRef<{ x: number; y: number; left: number; top: number } | null>(null);
  const [photo, setPhoto] = useState<{ width: number; height: number; step: number } | null>(null);
  const [room, setRoom] = useState({ width: 1, height: 1 });
  const [zoom, setZoom] = useState(1);
  const [tool, setTool] = useState<Tool>("remove");
  const [shape, setShape] = useState<"brush" | "box">("brush");
  const [brush, setBrush] = useState(20);
  const [crop, setCrop] = useState<Rect | null>(null);
  const [changes, setChanges] = useState(0);
  const [busy, setBusy] = useState(true);
  const [comparing, setComparing] = useState(false);
  const [leaving, setLeaving] = useState(false);
  const [error, setError] = useState("");

  /** Loads a part of the photo from the app and draws it. */
  const draw = useCallback(async (part: Rect | null, wide: number, high: number) => {
    const { x, y, width, height } = part ?? { x: 0, y: 0, width: wide, height: high };
    const pixels = new Uint8ClampedArray(await api.retouch.view(item.id, part));
    const image = new ImageData(pixels, width, height);
    picture.current?.getContext("2d")!.putImageData(image, x, y);
    return image;
  }, [item.id]);

  useEffect(() => {
    dialog.current?.showModal();
    dialog.current?.focus();
    let current = true;
    (async () => {
      const opened = await api.retouch.open(item.id);
      if (!current) return;
      const [wide, high] = [Math.ceil(opened.width / opened.step), Math.ceil(opened.height / opened.step)];
      for (const canvas of [picture, before, marks]) {
        canvas.current!.width = wide;
        canvas.current!.height = high;
      }
      const image = await draw(null, wide, high);
      if (!current) return;
      before.current!.getContext("2d")!.putImageData(image, 0, 0);
      setPhoto(opened);
      setBusy(false);
    })().catch((e) => current && setError(String(e)));
    return () => {
      current = false;
      if (!saving.current) void api.retouch.close(item.id);
    };
  }, [item.id, draw]);

  useEffect(() => {
    const watcher = new ResizeObserver(() => {
      const box = stage.current;
      if (box) setRoom({ width: box.clientWidth, height: box.clientHeight });
    });
    watcher.observe(stage.current!);
    return () => watcher.disconnect();
  }, []);

  // The whole photo fits at zoom 1.
  const fit = photo ? Math.min(room.width / photo.width, room.height / photo.height) : 0;
  const scale = fit * zoom;

  /** Zooms so that the point under the pointer, or the middle, stays where it is. */
  const zoomBy = useCallback((factor: number, at?: { clientX: number; clientY: number }) => {
    const box = stage.current!.getBoundingClientRect();
    const paper = picture.current!.getBoundingClientRect();
    const [left, top] = at ? [at.clientX - box.left, at.clientY - box.top] : [box.width / 2, box.height / 2];
    anchor.current = { x: (left + box.left - paper.left) / paper.width, y: (top + box.top - paper.top) / paper.height, left, top };
    setZoom((z) => Math.min(MAX_ZOOM, Math.max(1, z * factor)));
  }, []);
  useLayoutEffect(() => {
    const point = anchor.current;
    if (!point || !photo) return;
    anchor.current = null;
    stage.current!.scrollTo(point.x * photo.width * scale - point.left, point.y * photo.height * scale - point.top);
  }, [scale, photo]);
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

  async function work(change: () => Promise<Rect | null>, count: number) {
    if (!photo) return;
    setBusy(true);
    setError("");
    try {
      const part = await change();
      if (part) {
        await draw(part, 0, 0);
        setChanges((n) => n + count);
      }
    } catch (e) {
      setError(String(e));
    }
    marks.current?.getContext("2d")!.clearRect(0, 0, marks.current.width, marks.current.height);
    setBusy(false);
  }
  const undo = () => changes > 0 && !busy && work(() => api.retouch.undo(item.id), -1);

  function start(e: React.PointerEvent) {
    if (!photo || busy || e.button !== 0) return;
    e.preventDefault();
    const canvas = marks.current!;
    const box = canvas.getBoundingClientRect();
    const at = (event: { clientX: number; clientY: number }): Point => [
      Math.min(photo.width, Math.max(0, ((event.clientX - box.left) / box.width) * photo.width)),
      Math.min(photo.height, Math.max(0, ((event.clientY - box.top) / box.height) * photo.height)),
    ];
    const first = at(e);
    const radius = brush / scale;
    const boxed = tool === "crop" || shape === "box";
    const points = [first];
    const context = canvas.getContext("2d")!;
    context.strokeStyle = context.fillStyle = "rgb(240 166 58)";
    context.lineWidth = (2 * radius) / photo.step;
    context.lineCap = context.lineJoin = "round";
    const rect = (): Rect => {
      const [x, y] = points[points.length - 1];
      return { x: Math.min(x, first[0]), y: Math.min(y, first[1]), width: Math.abs(x - first[0]), height: Math.abs(y - first[1]) };
    };
    const show = () => {
      if (tool === "crop") return setCrop(whole(rect()));
      context.clearRect(0, 0, canvas.width, canvas.height);
      if (boxed) {
        const { x, y, width, height } = rect();
        return context.fillRect(x / photo.step, y / photo.step, width / photo.step, height / photo.step);
      }
      context.beginPath();
      context.moveTo(first[0] / photo.step, first[1] / photo.step);
      points.forEach(([x, y]) => context.lineTo(x / photo.step, y / photo.step));
      context.stroke();
    };
    const move = (event: PointerEvent) => {
      points.push(at(event));
      show();
    };
    const stop = (event: PointerEvent) => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", stop);
      window.removeEventListener("pointercancel", stop);
      const { width, height } = rect();
      const tiny = boxed && Math.min(width, height) * scale < 4;
      if (tool === "crop") return tiny ? setCrop(null) : undefined;
      if (event.type === "pointercancel" || tiny) return context.clearRect(0, 0, canvas.width, canvas.height);
      const area: Area = boxed ? { shape: "box", ...rect() } : { shape: "brush", points, radius };
      void work(() => api.retouch.apply(item.id, tool, area), 1);
    };
    if (!boxed) show();
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", stop);
    window.addEventListener("pointercancel", stop);
  }

  const dirty = changes > 0 || !!crop;
  const leave = () => (dirty ? setLeaving(true) : onClose());
  function onKey(e: React.KeyboardEvent) {
    if (e.ctrlKey && e.key.toLowerCase() === "z") {
      e.preventDefault();
      void undo();
    } else if (e.key === "[") setBrush((b) => Math.max(BRUSH.min, b - BRUSH.step));
    else if (e.key === "]") setBrush((b) => Math.min(BRUSH.max, b + BRUSH.step));
  }

  const [width, height] = crop ? [crop.width, crop.height] : [photo?.width ?? 0, photo?.height ?? 0];
  const painting = tool !== "crop" && shape === "brush";
  const percent = (part: number, all: number) => `${(part / all) * 100}%`;

  return (
    <dialog
      ref={dialog}
      className="editor retouch"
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
        <Choice label="Tool" options={TOOLS} value={tool} onChange={setTool} />
        {tool !== "crop" && <Choice label="Shape" options={SHAPES} value={shape} onChange={setShape} />}
        {painting && (
          <label className="size" title="[ and ]">
            Size <input type="range" min={BRUSH.min} max={BRUSH.max} value={brush} onChange={(e) => setBrush(Number(e.target.value))} />
          </label>
        )}
        {tool === "crop" && crop && <button onClick={() => setCrop(null)}>Clear crop</button>}
        <div className="right">
          <button className="quiet square" disabled={!changes || busy} aria-label="Undo" title="Undo (Ctrl+Z)" onClick={undo}><Icon name="undo" /></button>
          <button
            className="quiet"
            disabled={!changes}
            onPointerDown={() => setComparing(true)}
            onPointerUp={() => setComparing(false)}
            onPointerLeave={() => setComparing(false)}
            title="Hold to see the original"
          >
            Original
          </button>
          <button className="quiet square" disabled={zoom <= 1} aria-label="Zoom out" title="Ctrl + wheel" onClick={() => zoomBy(1 / 1.5)}><Icon name="minus" /></button>
          <button className="quiet square" disabled={zoom >= MAX_ZOOM} aria-label="Zoom in" title="Ctrl + wheel" onClick={() => zoomBy(1.5)}><Icon name="plus" /></button>
        </div>
      </div>

      <div className="stage" ref={stage} style={{ overflow: zoom > 1 ? "auto" : "hidden" }}>
        <div
          className={`paper ${busy ? "busy" : ""}`}
          style={{
            width: (photo?.width ?? 0) * scale,
            height: (photo?.height ?? 0) * scale,
            cursor: busy ? "progress" : painting ? circle(brush) : "crosshair",
          }}
          onPointerDown={start}
        >
          <canvas ref={picture} />
          <canvas ref={before} hidden={!comparing} />
          <canvas ref={marks} className="marks" />
          {crop && photo && (
            <i
              className="crop"
              style={{
                left: percent(crop.x, photo.width),
                top: percent(crop.y, photo.height),
                width: percent(crop.width, photo.width),
                height: percent(crop.height, photo.height),
              }}
            />
          )}
        </div>
        {!photo && !error && <p className="note" role="status">Opening the photo…</p>}
      </div>

      <footer>
        {leaving ? (
          <>
            <p>Leave without saving?</p>
            <button onClick={() => setLeaving(false)}>Keep editing</button>
            <button className="primary" onClick={onClose}>Leave</button>
          </>
        ) : (
          <>
            <div>
              {error ? (
                <p className="error" role="alert">{error}</p>
              ) : photo && busy ? (
                <p role="status">Working…</p>
              ) : (
                <p>
                  {tool === "crop" ? "Drag a frame around the part to keep." : `Paint over a logo or text to ${tool} it.`}
                  {photo && <span className="hint"> {width} × {height}, {((width * height) / 1e6).toFixed(1)} MP</span>}
                  {photo && width * height < MIN_PIXELS && <span className="over"> Agencies want at least 4 MP.</span>}
                </p>
              )}
              <p className="hint">
                {editorial ? "Shutterstock rejects editorial photos with anything removed or blurred. Cropping is fine." : "The original stays. The new photo goes to the Retouched folder next to it."}
              </p>
            </div>
            <button className="quiet" onClick={leave}>Cancel</button>
            <button
              className="primary"
              disabled={!dirty || busy}
              onClick={() => {
                saving.current = true;
                onClose();
                onSave(crop);
              }}
            >
              Save as new photo
            </button>
          </>
        )}
      </footer>
    </dialog>
  );
}

function Choice<T extends string>(props: { label: string; options: readonly (readonly [T, string])[]; value: T; onChange: (value: T) => void }) {
  return (
    <div className="choice" role="group" aria-label={props.label}>
      {props.options.map(([value, name]) => (
        <button key={value} aria-pressed={value === props.value} onClick={() => props.onChange(value)}>{name}</button>
      ))}
    </div>
  );
}

/** Whole pixels, without going over the edge. */
const whole = ({ x, y, width, height }: Rect): Rect => {
  const [left, top] = [Math.ceil(x), Math.ceil(y)];
  return { x: left, y: top, width: Math.max(0, Math.floor(x + width) - left), height: Math.max(0, Math.floor(y + height) - top) };
};

/** A pointer that shows how much the brush covers. */
function circle(radius: number) {
  const size = 2 * radius + 4;
  const ring = (r: number, color: string) => `<circle cx="${size / 2}" cy="${size / 2}" r="${r}" fill="none" stroke="${color}"/>`;
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}">${ring(radius, "white")}${ring(radius + 1, "black")}</svg>`;
  return `url("data:image/svg+xml,${encodeURIComponent(svg)}") ${size / 2} ${size / 2}, crosshair`;
}
