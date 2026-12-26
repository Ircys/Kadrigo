import { number } from "./language";
import { clamp } from "./player";

const MAX = 15;
type Point = [number, number];
/** Without rounding, the slider would show more than it can be set to. */
const allowed = (degrees: number) => clamp(Math.round(degrees * 10) / 10, -MAX, MAX);

/** How much a turned picture has to grow to leave no empty corners. */
export function growth({ width, height }: { width: number; height: number }, degrees: number) {
  const turn = (Math.abs(degrees) * Math.PI) / 180;
  return Math.cos(turn) + Math.max(width / height, height / width) * Math.sin(turn);
}

/** The angle at which a line drawn on a picture turned by `degrees` becomes level or upright. */
export function levelled(degrees: number, from: Point, to: Point) {
  const tilt = (Math.atan2(to[1] - from[1], to[0] - from[0]) * 180) / Math.PI;
  return allowed(degrees - (tilt - 90 * Math.round(tilt / 90)));
}

export function Angle(props: { label: string; value: number; disabled?: boolean; onChange: (degrees: number) => void }) {
  return (
    <label className="size">
      {props.label}
      <input
        type="range"
        min={-MAX}
        max={MAX}
        step={0.1}
        value={props.value}
        disabled={props.disabled}
        onChange={(e) => props.onChange(allowed(Number(e.target.value)))}
        // In the Trim window the arrows also move through the clip.
        onKeyDown={(e) => e.key.startsWith("Arrow") && e.stopPropagation()}
      />
      <span className="angle">{number(props.value, 1, 1)}°</span>
    </label>
  );
}
