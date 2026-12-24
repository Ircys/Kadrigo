import { useCallback, useEffect, useRef, useState } from "react";
import { api, type Area, type Effect, type Rect } from "./api";
import { Icon } from "./Icons";
import type { Item } from "./item";
import { follow, pointIn, useZoom } from "./zoom";

type Tool = Effect | "crop";
type Props = { item: Item; editorial: boolean; onClose: () => void; onSave: (crop: Rect | null) => void };

const TOOLS = [["remove", "Remove"], ["blur", "Blur"], ["crop", "Crop"]] as const;
const SHAPES = [["brush", "Brush"], ["box", "Rectangle"]] as const;
const BRUSH = { min: 4, max: 60, step: 4 };
const MIN_PIXELS = 4e6;

/** Full window for one photo: mark a place, and it is removed or blurred at once. */
export function RetouchEditor({ item, editorial, onClose, onSave }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const picture = useRef<HTMLCanvasElement>(null);
  const before = useRef<HTMLCanvasElement>(null);
  const marks = useRef<HTMLCanvasElement>(null);
  const saving = useRef(false);
  const [photo, setPhoto] = useState<{ width: number; height: number; step: number } | null>(null);
  const [tool, setTool] = useState<Tool>("remove");
  const [shape, setShape] = useState<"brush" | "box">("brush");
  const [brush, setBrush] = useState(20);
  const [crop, setCrop] = useState<Rect | null>(null);
  const [changes, setChanges] = useState(0);
  const [busy, setBusy] = useState(true);
  const [comparing, setComparing] = useState(false);
  const [leaving, setLeaving] = useState(false);
  const [error, setError] = useState("");
  const { frame, paper, scale, width: wide, height: high, buttons } = useZoom(photo);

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
    const at = pointIn(canvas, photo);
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
    const stop = (done: boolean) => {
      const { width, height } = rect();
      const tiny = boxed && Math.min(width, height) * scale < 4;
      if (tool === "crop") return tiny ? setCrop(null) : undefined;
      if (!done || tiny) return context.clearRect(0, 0, canvas.width, canvas.height);
      const area: Area = boxed ? { shape: "box", ...rect() } : { shape: "brush", points, radius };
      void work(() => api.retouch.apply(item.id, tool, area), 1);
    };
    if (!boxed) show();
    follow(move, stop);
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
          {buttons}
        </div>
      </div>

      <div className="stage" {...frame}>
        <div
          ref={paper}
          className={`paper ${busy ? "busy" : ""}`}
          style={{
            width: wide,
            height: high,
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
          <Leave onStay={() => setLeaving(false)} onLeave={onClose} />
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

export function Leave({ onStay, onLeave }: { onStay: () => void; onLeave: () => void }) {
  return (
    <>
      <p>Leave without saving?</p>
      <button onClick={onStay}>Keep editing</button>
      <button className="primary" onClick={onLeave}>Leave</button>
    </>
  );
}

export function Choice<T extends string>(props: { label: string; options: readonly (readonly [T, string])[]; value: T; onChange: (value: T) => void }) {
  return (
    <div className="choice" role="group" aria-label={props.label}>
      {props.options.map(([value, name]) => (
        <button key={value} aria-pressed={value === props.value} onClick={() => props.onChange(value)}>{name}</button>
      ))}
    </div>
  );
}

/** Whole pixels, without going over the edge. */
export const whole = ({ x, y, width, height }: Rect): Rect => {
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
