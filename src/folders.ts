/** Folders in the side bar. They stay there until the user removes them, with everything that is not saved to files yet. */
import { api } from "./api";
import { NOWHERE, type License, type Place } from "./license";
import { read } from "./stored";

export type FolderData = {
  /** Where the copies go. Empty means the usual place next to the folder. */
  output: string;
  /** What the user tells the AI about the whole folder. */
  note: string;
  license: License;
  place: Place;
  /** Notes for the AI about single files, by name. */
  notes: Record<string, string>;
  /** Keywords from templates for files that have no description yet, by name. */
  extras: Record<string, string>;
  /** Names of files that the user left out. */
  out: string[];
  /** How many files have texts that are not in their copies yet. */
  unsaved: number;
};
export type Folder = FolderData & { path: string; shown: boolean };

export const fresh = (path: string): Folder => ({ path, shown: true, output: "", note: "", license: "commercial", place: NOWHERE, notes: {}, extras: {}, out: [], unsaved: 0 });

/** One after another, so that an older state never replaces a newer one. */
let last: Promise<unknown> = Promise.resolve();
export function keep({ path, shown, ...data }: Folder) {
  const done = last.then(() => api.keepFolder(path, JSON.stringify(data), shown));
  last = done.catch(() => {});
  return done;
}

export async function readFolders(): Promise<Folder[]> {
  const list = (await api.folders()).map(({ path, data, shown }) => ({ ...fresh(path), ...JSON.parse(data), path, shown }) as Folder);
  // Up to version 0.15.0 the window kept the last five folders itself.
  const old = read<string[]>("recent", []);
  const out = read<Record<string, string[]>>("out", {});
  for (const path of [...old].reverse()) {
    if (list.some((folder) => folder.path === path)) continue;
    const folder = { ...fresh(path), out: out[path] ?? [] };
    await keep(folder);
    list.unshift(folder);
  }
  localStorage.removeItem("recent");
  localStorage.removeItem("out");
  return list;
}
