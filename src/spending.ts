/** What the AI has cost on this computer, month by month, and the user's own monthly limit. In dollars. */
import { read } from "./stored";

const thisMonth = () => {
  const now = new Date();
  return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}`;
};

const months = () => read<Record<string, number>>("spent", {});

export const spent = () => months()[thisMonth()] ?? 0;
export const spend = (cost: number) => localStorage.setItem("spent", JSON.stringify({ ...months(), [thisMonth()]: spent() + cost }));

export const limit = () => read<number | null>("limit", null);
export const setLimit = (value: number | null) => localStorage.setItem("limit", JSON.stringify(value));

/** Whether something at this price still fits in the limit. What is free always does. */
export const fits = (price: number) => price === 0 || spent() + price <= (limit() ?? Infinity);
