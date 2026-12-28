import type { Fault, Problem } from "./api";
import type { Item } from "./item";
import { number, t, type Text } from "./language";

/** With what the user can do about it in the app. */
const TEXTS: Record<Fault, [name: Text, advice?: Text]> = {
  shaky: ["Shaky picture"],
  flickering: ["Flickering light"],
  noisy: ["A lot of noise"],
  dark: ["Very dark"],
  burnt: ["Large white areas without details"],
  tilted: ["Tilted horizon, by {n}°", "You can straighten it in More tools"],
  blackStart: ["Black at the start, {n} s", "Trim can cut it off"],
  blackEnd: ["Black at the end, {n} s", "Trim can cut it off"],
};

export const faultName = ({ fault, amount }: Problem) => t(TEXTS[fault][0], { n: number(Math.abs(amount), fault === "tilted" ? 1 : 2) });
export const advice = ({ fault }: Problem) => (TEXTS[fault][1] ? t(TEXTS[fault][1]) : "");
/** What the check found in a file. Before the check there is nothing. */
export const faultsOf = ({ info }: Item): Problem[] => info?.problems ?? [];
