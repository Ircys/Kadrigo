import type { Info, Kind, Quality } from "./api";

export const files = (n: number) => `${n} ${n === 1 ? "file" : "files"}`;

export function size(bytes: number) {
  const [value, unit] = bytes >= 1e9 ? [bytes / 1e9, "GB"] : [bytes / 1e6, "MB"];
  return `${value.toLocaleString("en", { maximumFractionDigits: 1 })} ${unit}`;
}

export function dollars(value: number) {
  if (value > 0 && value < 0.01) return "under $0.01";
  return `$${value.toLocaleString("en", { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
}

/** 38.04 becomes 0:38.0. */
export function clock(seconds: number) {
  const tenths = Math.round(seconds * 10);
  return `${Math.floor(tenths / 600)}:${((tenths % 600) / 10).toFixed(1).padStart(4, "0")}`;
}

export function details(info: Info, kind: Kind) {
  const parts = [`${info.width} × ${info.height}`];
  if (kind === "video") {
    parts.push(`${info.duration.toLocaleString("en", { maximumFractionDigits: 1 })} s`);
    if (info.fps) parts.push(`${Math.round(info.fps)} fps`);
  }
  return parts.join(" · ");
}

/** Rough cost of one file in dollars. */
const COST: Record<Quality, Record<Kind, number>> = {
  fast: { photo: 0.0004, video: 0.0006 },
  precise: { photo: 0.008, video: 0.012 },
};

export const estimate = (kinds: Kind[], quality: Quality) =>
  kinds.reduce((sum, kind) => sum + COST[quality][kind], 0);

/** Adds words at the end. When there is no room, the last old ones make way. */
export function addKeywords(text: string, added: string[], max: number) {
  const known = parseKeywords(text);
  const fresh = added.filter((word) => !includes(known, word));
  return [...known.slice(0, Math.max(0, max - fresh.length)), ...fresh].slice(0, max).join(", ");
}

export const removeKeywords = (text: string, removed: string[]) =>
  parseKeywords(text).filter((word) => !includes(removed, word)).join(", ");

const includes = (words: string[], word: string) => words.some((w) => w.toLowerCase() === word.toLowerCase());

export const parseKeywords = (text: string) =>
  text.split(/[,;\n]/).map((k) => k.trim()).filter(Boolean);
