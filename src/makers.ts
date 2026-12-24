import type { Quality } from "./api";

/** Whose AI writes the texts. `local` runs on this computer, through Ollama. */
export type Maker = "claude" | "gemini" | "openai" | "local";
/** `model` is the name of a local model, and empty for the others. */
export type Chosen = { maker: Maker; model: string };

export const MAKERS: Maker[] = ["claude", "gemini", "openai", "local"];

/** `company` sends the bill. */
export const NAMES: Record<Maker, { name: string; company: string }> = {
  claude: { name: "Claude", company: "Anthropic" },
  gemini: { name: "Gemini", company: "Google" },
  openai: { name: "OpenAI", company: "OpenAI" },
  local: { name: "Local", company: "" },
};

type Paid = Exclude<Maker, "local">;
type Price = {
  /** Rough cost of one file in dollars. */
  photo: number;
  video: number;
  /** How much less one file costs in a bigger batch, where the instructions are paid for once. */
  saved: number;
  /** Dollars per million tokens, the same as in crates/core/src/ask.rs. */
  input: number;
  output: number;
};

/** Claude was measured on real files. The others are counted from their price lists. */
export const PRICES: Record<Paid, Record<Quality, Price>> = {
  claude: {
    fast: { photo: 0.0004, video: 0.0006, saved: 0.0001, input: 0.1, output: 0.5 },
    precise: { photo: 0.008, video: 0.012, saved: 0.002, input: 2, output: 10 },
  },
  gemini: {
    fast: { photo: 0.003, video: 0.005, saved: 0, input: 0.3, output: 2.5 },
    precise: { photo: 0.01, video: 0.018, saved: 0, input: 1.5, output: 7.5 },
  },
  openai: {
    fast: { photo: 0.0008, video: 0.001, saved: 0, input: 0.1, output: 0.5 },
    precise: { photo: 0.008, video: 0.01, saved: 0, input: 1, output: 5 },
  },
};

/** Tokens in one picture of this size. */
export function pictureTokens(maker: Paid, width: number, height: number) {
  if (maker === "gemini") return 1120;
  const [side, times] = maker === "openai" ? [32, 1.2] : [28, 1];
  return Math.ceil(width / side) * Math.ceil(height / side) * times;
}

/** How many times more Precise costs than Fast. */
export const timesMore = (maker: Paid) => Math.round(PRICES[maker].precise.photo / PRICES[maker].fast.photo);
