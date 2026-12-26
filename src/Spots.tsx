import type { Spot } from "./api";
import { t } from "./language";

/** A spot found in the picture. Those that stay are not dust. */
export type Found = Spot & { stays?: boolean };
type Props = { spots: Found[]; size: { width: number; height: number }; disabled: boolean; onClick: (spot: Found) => void };

/** Circles around spots of dust. */
export function Spots({ spots, size, disabled, onClick }: Props) {
  const percent = (part: number, all: number) => `${(part / all) * 100}%`;
  return spots.map((spot, i) => (
    <button
      key={i}
      className="spot"
      aria-label={t("Spot {n}", { n: i + 1 })}
      aria-pressed={!spot.stays}
      disabled={disabled}
      style={{ left: percent(spot.x, size.width), top: percent(spot.y, size.height), width: `max(24px, ${percent(spot.radius * 5, size.width)})` }}
      onPointerDown={(e) => e.stopPropagation()}
      onClick={() => onClick(spot)}
    />
  ));
}

export const plain = (spots: Found[]): Spot[] => spots.map(({ x, y, radius }) => ({ x, y, radius }));
