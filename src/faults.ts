import type { Fault, Problem } from "./api";
import type { Item } from "./item";
import { number, t, type Text } from "./language";

const TEXTS: Record<Fault, [name: Text, fix?: Text]> = {
  shaky: ["Shaky picture", "Stabilize it. The edges get cropped slightly"],
  flickering: ["Flickering light", "Even out the light"],
  noisy: ["A lot of noise", "Smooth out the noise"],
  dark: ["Very dark", "Brighten it"],
  burnt: ["Large white areas without details"],
  tilted: ["Tilted horizon, by {n}°", "Straighten it. The edges get cropped slightly"],
  blackStart: ["Black at the start, {n} s", "Cut it off"],
  blackEnd: ["Black at the end, {n} s", "Cut it off"],
};

export const faultName = ({ fault, amount }: Problem) => t(TEXTS[fault][0], { n: number(Math.abs(amount), fault === "tilted" ? 1 : 2) });
/** What the app can do about it, or an empty text. */
export const cure = ({ fault }: Problem) => (TEXTS[fault][1] ? t(TEXTS[fault][1]) : "");
/** What the check found in a file. Before the check there is nothing. */
export const faultsOf = ({ info }: Item): Problem[] => info?.problems ?? [];
