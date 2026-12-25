import changelog from "../CHANGELOG.md?raw";
import { version } from "../package.json";

export type News = { version: string; changes: string[] };

const all: News[] = changelog.split(/^## /m).slice(1).map((part) => {
  const [name, ...lines] = part.split("\n");
  return { version: name.trim(), changes: lines.filter((line) => line.startsWith("- ")).map((line) => line.slice(2)) };
});

const isAfter = (a: string, b: string) => a.localeCompare(b, "en", { numeric: true }) > 0;

/** The current version on its own. */
export const latest = () => all.filter((news) => news.version === version);

/** What changed since the version that ran here before. Empty for a new user and when nothing changed. */
export function unread(): News[] {
  const before = localStorage.getItem("version");
  // Versions before 0.20 did not leave their number.
  if (!before) return localStorage.getItem("guide") ? latest() : [];
  return all.filter((news) => isAfter(news.version, before) && !isAfter(news.version, version)).slice(0, 5);
}

export const markRead = () => localStorage.setItem("version", version);
