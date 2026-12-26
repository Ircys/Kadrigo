import { useCallback, useEffect, useRef, useState } from "react";
import { api, type Area, type Effect, type Rect, type Shown, type Spot } from "./api";
import { Icon } from "./Icons";
import { number, said, t } from "./language";
import type { Item } from "./item";
import { type Found, plain, Spots } from "./Spots";
import { Angle, growth, levelled } from "./straighten";
import { follow, pointIn, useZoom } from "./zoom";

type Tool = Effect | "dust" | "crop" | "straighten";
type Props = { item: Item; editorial: boolean; onClose: () => void; onSave: (crop: Rect | null) => void };

const TOOLS = [["remove", t("Remove")], ["blur", t("Blur")], ["dust", t("Dust")], ["crop", t("Crop")], ["straighten", t("Straighten")]] as const;
const SHAPES = [["brush", t("Brush")], ["box", t("Rectangle")]] as const;
const BRUSH = { min: 4, max: 60, step: 4 };
const MIN_PIXELS = 4e6;

const HINTS: Record<Exclude<Tool, "dust">, string> = {
  remove: t("Paint over a logo or text to remove it."),
  blur: t("Paint over a logo or text to blur it."),
  crop: t("Draw a frame around the part you want to keep."),
  straighten: t("Draw a line along the horizon or a wall, or move the slider."),
};

/** Full window for one photo: mark a place, and it is removed or blurred at once. */
export function RetouchEditor({ item, editorial, onClose, onSave }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const picture = useRef<HTMLCanvasElement>(null);
  const before = useRef<HTMLCanvasElement>(null);
  const marks = useRef<HTMLCanvasElement>(null);
  const saving = useRef(false);
  /** The photo from before each turn. */
  const level = useRef<OffscreenCanvas[]>([]);
  const [photo, setPhoto] = useState<Shown | null>(null);
  const [tool, setTool] = useState<Tool>("remove");
  const [shape, setShape] = useState<"brush" | "box">("brush");
  const [brush, setBrush] = useState(20);
  const [crop, setCrop] = useState<Rect | null>(null);
  /** Spots that dust on the sensor could have left. `null` until the photo is searched. */
  const [spots, setSpots] = useState<Found[] | null>(null);
  /** The angle on the slider. The app turns the full photo to it a moment later. */
  const [angle, setAngle] = useState(0);
  const [busy, setBusy] = useState(true);
  const [comparing, setComparing] = useState(false);
  const [leaving, setLeaving] = useState(false);
  const [error, setError] = useState("");
  const { frame, paper, scale, width: wide, height: high, buttons } = useZoom(photo);

  /** Loads the changed part of the photo from the app and draws it. */
  const draw = useCallback(async ({ width, height, step, part }: Shown) => {
    const image = new ImageData(new Uint8ClampedArray(await api.retouch.view(item.id, part)), part.width, part.height);
    const [wide, high] = [Math.ceil(width / step), Math.ceil(height / step)];
    for (const canvas of [picture.current, marks.current])
      if (canvas && (canvas.width !== wide || canvas.height !== high)) Object.assign(canvas, { width: wide, height: high });
    picture.current?.getContext("2d")!.putImageData(image, part.x, part.y);
    return image;
  }, [item.id]);

  useEffect(() => {
    dialog.current?.showModal();
    dialog.current?.focus();
    let current = true;
    (async () => {
      const opened = await api.retouch.open(item.id);
      if (!current) return;
      const image = await draw(opened);
      if (!current) return;
      Object.assign(before.current!, { width: image.width, height: image.height });
      before.current!.getContext("2d")!.putImageData(image, 0, 0);
      setPhoto(opened);
      setBusy(false);
    })().catch((e) => current && setError(String(e)));
    return () => {
      current = false;
      if (!saving.current) void api.retouch.close(item.id);
    };
  }, [item.id, draw]);

  async function work(change: () => Promise<Shown>) {
    if (!photo) return;
    setBusy(true);
    setError("");
    try {
      const next = await change();
      await draw(next);
      level.current.length = next.turns;
      if (next.width !== photo.width || next.height !== photo.height) setCrop(null);
      setPhoto(next);
      // The slider may have moved on in the meantime.
      setAngle((now) => (now === angle ? next.degrees : now));
    } catch (e) {
      setError(String(e));
      setAngle(photo.degrees);
    }
    marks.current?.getContext("2d")!.clearRect(0, 0, marks.current.width, marks.current.height);
    setBusy(false);
  }
  const undo = () => changes > 0 && !waiting && work(() => api.retouch.undo(item.id));

  useEffect(() => {
    if (tool !== "dust" || !photo) return;
    let current = true;
    setSpots(null);
    api.retouch.dust(item.id).then((found) => current && setSpots(found), (e) => current && setError(String(e)));
    return () => {
      current = false;
    };
  }, [tool, photo, item.id]);
  const dust = (spots ?? []).filter((spot) => !spot.stays);

  /** Shows the turned photo at once, without the empty corners. */
  function straighten(degrees: number) {
    if (!photo) return;
    const canvas = picture.current!;
    if (!photo.degrees && level.current.length === photo.turns) {
      const copy = new OffscreenCanvas(canvas.width, canvas.height);
      copy.getContext("2d")!.drawImage(canvas, 0, 0);
      level.current.push(copy);
    }
    const from = level.current[level.current.length - 1];
    const grow = growth(from, degrees) * (canvas.width / from.width);
    const context = canvas.getContext("2d")!;
    context.save();
    context.translate(canvas.width / 2, canvas.height / 2);
    context.rotate((degrees * Math.PI) / 180);
    context.scale(grow, grow);
    context.drawImage(from, -from.width / 2, -from.height / 2);
    context.restore();
    setAngle(degrees);
  }
  useEffect(() => {
    if (!photo || busy || angle === photo.degrees) return;
    const timer = setTimeout(() => void work(() => api.retouch.straighten(item.id, angle)), 250);
    return () => clearTimeout(timer);
  });

  function start(e: React.PointerEvent) {
    if (!photo || waiting || tool === "dust" || e.button !== 0) return;
    e.preventDefault();
    const canvas = marks.current!;
    const at = pointIn(canvas, photo);
    const first = at(e);
    const radius = (tool === "straighten" ? 1 : brush) / scale;
    const boxed = tool === "crop" || (tool !== "straighten" && shape === "box");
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
      if (tool === "straighten") points.splice(1, points.length - 2);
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
      if (tool === "straighten" || !done || tiny) context.clearRect(0, 0, canvas.width, canvas.height);
      if (!done || tiny) return;
      if (tool === "straighten") {
        if (Math.hypot(width, height) * scale > 20) straighten(levelled(angle, first, points[points.length - 1]));
        return;
      }
      const area: Area = boxed ? { shape: "box", ...rect() } : { shape: "brush", points, radius };
      void work(() => api.retouch.apply(item.id, tool, area));
    };
    if (!boxed) show();
    follow(move, stop);
  }

  const changes = photo?.changes ?? 0;
  const waiting = busy || angle !== photo?.degrees;
  const dirty = changes > 0 || !!crop;
  const leave = () => (dirty ? setLeaving(true) : onClose());
  function onKey(e: React.KeyboardEvent) {
    if (e.key === "Escape") {
      // The browser lets a page stop only the first Escape, and the second one would throw the work away.
      e.preventDefault();
      leave();
    } else if (e.ctrlKey && e.key.toLowerCase() === "z") {
      e.preventDefault();
      void undo();
    } else if (e.key === "[") setBrush((b) => Math.max(BRUSH.min, b - BRUSH.step));
    else if (e.key === "]") setBrush((b) => Math.min(BRUSH.max, b + BRUSH.step));
  }

  const [width, height] = crop ? [crop.width, crop.height] : [photo?.width ?? 0, photo?.height ?? 0];
  const marking = tool === "remove" || tool === "blur";
  const painting = marking && shape === "brush";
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
        <h2>{t("Retouch {name}", { name: item.name })}</h2>
        <button className="quiet square" aria-label={t("Close")} title={t("Close")} onClick={leave}><Icon name="close" /></button>
      </header>

      <div className="controls">
        <Choice label={t("Tool")} options={TOOLS} value={tool} onChange={setTool} />
        {marking && <Choice label={t("Shape")} options={SHAPES} value={shape} onChange={setShape} />}
        {painting && (
          <label className="size" title={t("Keys [ and ]")}>
            {t("Size")} <input type="range" min={BRUSH.min} max={BRUSH.max} value={brush} onChange={(e) => setBrush(Number(e.target.value))} />
          </label>
        )}
        {tool === "dust" && dust.length > 0 && (
          <button disabled={waiting} onClick={() => work(() => api.retouch.clean(item.id, plain(dust)))}>
            {t("Remove {n} {n:spot|spots}", { n: dust.length })}
          </button>
        )}
        {tool === "straighten" && <Angle label={t("Angle")} value={angle} onChange={straighten} />}
        {tool === "crop" && crop && <button onClick={() => setCrop(null)}>{t("Clear crop")}</button>}
        <div className="right">
          <button className="quiet square" disabled={!changes || waiting} aria-label={t("Undo")} title={t("Undo (Ctrl+Z)")} onClick={undo}><Icon name="undo" /></button>
          <button
            className="quiet"
            disabled={!changes}
            onPointerDown={() => setComparing(true)}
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
        <div
          ref={paper}
          className={`paper ${busy ? "busy" : ""}`}
          style={{
            width: wide,
            height: high,
            cursor: busy ? "progress" : painting ? circle(brush) : tool === "dust" ? "default" : "crosshair",
          }}
          onPointerDown={start}
        >
          <canvas ref={picture} />
          <canvas ref={before} hidden={!comparing} />
          <canvas ref={marks} className="marks" />
          {tool === "straighten" && <i className="grid" />}
          {tool === "dust" && photo && spots && (
            <Spots
              spots={spots}
              size={photo}
              disabled={waiting}
              onClick={(spot) => setSpots(spots.map((one) => (one === spot ? { ...one, stays: !one.stays } : one)))}
            />
          )}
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
        {!photo && !error && <p className="note" role="status">{t("Opening the photo…")}</p>}
      </div>

      <footer>
        {leaving ? (
          <Leave onStay={() => setLeaving(false)} onLeave={onClose} />
        ) : (
          <>
            <div>
              {error ? (
                <p className="error" role="alert">{said(error)}</p>
              ) : photo && busy ? (
                <p role="status">{t("Working…")}</p>
              ) : (
                <p>
                  {tool === "dust" ? dustHint(spots) : HINTS[tool]}
                  {photo && <span className="hint"> {width} × {height}, {number((width * height) / 1e6, 1, 1)} MP</span>}
                  {photo && width * height < MIN_PIXELS && <span className="over"> {t("Agencies need at least 4 MP.")}</span>}
                </p>
              )}
              <p className="hint">
                {editorial ? t("Shutterstock does not accept retouched editorial photos. Cropping is allowed.") : t("The original stays unchanged. The new photo is saved in the Retouched folder.")}
              </p>
            </div>
            <button className="quiet" onClick={leave}>{t("Cancel")}</button>
            <button
              className="primary"
              disabled={!dirty || waiting}
              onClick={() => {
                saving.current = true;
                onClose();
                onSave(crop);
              }}
            >
              {t("Save as new photo")}
            </button>
          </>
        )}
      </footer>
    </dialog>
  );
}

function dustHint(spots: Spot[] | null) {
  if (!spots) return t("Looking for spots left by dust on the sensor…");
  if (!spots.length) return t("No dust found in the smooth parts of the photo.");
  return t("Found {n} {n:dark spot|dark spots}. Click a spot to keep it.", { n: spots.length });
}

export function Leave({ onStay, onLeave }: { onStay: () => void; onLeave: () => void }) {
  return (
    <>
      <p>{t("Leave without saving?")}</p>
      <button onClick={onStay}>{t("Keep editing")}</button>
      <button className="primary" onClick={onLeave}>{t("Leave")}</button>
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
