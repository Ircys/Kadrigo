import type { Info, Kind, Quality } from "./api";
import { pictureTokens, PRICES, type Maker } from "./makers";

export const files = (n: number) => `${n} ${n === 1 ? "file" : "files"}`;

export function size(bytes: number) {
  const [value, unit] = bytes >= 1e9 ? [bytes / 1e9, "GB"] : [bytes / 1e6, "MB"];
  return `${value.toLocaleString("en", { maximumFractionDigits: 1 })} ${unit}`;
}

export function dollars(value: number) {
  if (value > 0 && value < 0.01) return "under $0.01";
  return `$${value.toLocaleString("en", { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
}

/** `about $0.12`, for prices known only roughly. */
export const roughly = (value: number) => (value < 0.01 ? "less than $0.01" : `about ${dollars(value)}`);

/** 38.04 becomes 0:38.0. */
export function clock(seconds: number) {
  const tenths = Math.round(seconds * 10);
  return `${Math.floor(tenths / 600)}:${((tenths % 600) / 10).toFixed(1).padStart(4, "0")}`;
}

/** `0:38`, the way the brand check writes times. */
export const shortClock = (seconds: number) => clock(Math.floor(seconds)).slice(0, -2);

export function details(info: Info, kind: Kind) {
  const parts = [`${info.width} × ${info.height}`];
  if (kind === "video") {
    parts.push(`${info.duration.toLocaleString("en", { maximumFractionDigits: 1 })} s`);
    if (info.fps) parts.push(`${Math.round(info.fps)} fps`);
    if (info.sound) parts.push("sound");
  }
  return parts.join(" · ");
}

/** How many files the AI describes at the same time. A local model takes them one by one. */
export const atOnce = (maker: Maker) => (maker === "local" ? 1 : 4);

export function estimate(kinds: Kind[], maker: Maker, quality: Quality) {
  if (maker === "local") return 0;
  const price = PRICES[maker][quality];
  return kinds.reduce((sum, kind) => sum + price[kind] - (kinds.length > atOnce(maker) ? price.saved : 0), 0);
}

/** How many pictures the AI gets in a closer look for brands. */
export const checkPictures = (info: Info, kind: Kind) =>
  kind === "photo" ? 4 : Math.min(20, Math.max(2, Math.ceil(info.duration / 2) + 1));

/** Dollars for a closer look for brands, from the same picture sizes as `details` in crates/core/src/preview.rs. */
export function checkPrice(info: Info, kind: Kind, maker: Maker, quality: Quality) {
  if (maker === "local") return 0;
  const { input, output } = PRICES[maker][quality];
  const count = checkPictures(info, kind);
  const part = kind === "photo" ? 0.55 : 1;
  const scale = Math.min(1, 1920 / (Math.max(info.width, info.height) * part));
  const tokens = count * pictureTokens(maker, info.width * part * scale, info.height * part * scale) + 1000;
  return (tokens * input + 1000 * output) / 1e6;
}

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

export const count = (number: number, what: string) => `${number} ${what}${number === 1 ? "" : "s"}`;
