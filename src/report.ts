import type { Item } from "./item";

const typeOf = (name: string) => name.split(".").pop()!.toUpperCase();

/** What happened, for a bug report. Names of files and folders become `…`. */
export function reportOf(about: string[], items: Item[], errors: string[], places: string[]) {
  const counts = new Map<string, number>();
  for (const { name } of items) counts.set(typeOf(name), (counts.get(typeOf(name)) ?? 0) + 1);
  const failed = items.flatMap((item) => (item.error ? [`${typeOf(item.name)}: ${item.error}`] : []));
  const secret = [...places, ...items.flatMap(({ name, short, remade }) => [name, name.split(/[\\/]/).pop()!, short, remade])]
    .filter((text): text is string => !!text)
    .sort((a, b) => b.length - a.length);
  const clean = (text: string) => secret.reduce((left, name) => left.split(name).join("…"), text);
  const list = [...new Set([...errors, ...failed].map(clean))].slice(-10);
  return [
    ...about,
    `Files: ${[...counts].map(([type, count]) => `${count} ${type}`).join(", ") || "none open"}`,
    ...(list.length ? ["Errors:", ...list.map((error) => `- ${error}`)] : ["No errors since the app was opened"]),
  ].join("\n");
}
