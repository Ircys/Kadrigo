/** Recently used folders, newest first, with the names of files that the user left out. */
const MAX = 5;

export function read<T>(name: string, empty: T): T {
  try {
    return JSON.parse(localStorage.getItem(name) ?? "") ?? empty;
  } catch {
    return empty;
  }
}

export function recentFolders(): string[] {
  const list = read<unknown>("recent", []);
  return Array.isArray(list) ? list.filter((path) => typeof path === "string") : [];
}

const store = (list: string[]) => localStorage.setItem("recent", JSON.stringify(list.slice(0, MAX)));

export const rememberFolder = (path: string) => store([path, ...recentFolders().filter((p) => p !== path)]);
export const forgetFolder = (path: string) => store(recentFolders().filter((p) => p !== path));

export const leftOut = (folder: string) => read<Record<string, string[]>>("out", {})[folder] ?? [];
export function rememberLeftOut(folder: string, names: string[]) {
  const recent = recentFolders();
  const others = Object.entries(read<Record<string, string[]>>("out", {})).filter(([path]) => recent.includes(path));
  localStorage.setItem("out", JSON.stringify({ ...Object.fromEntries(others), [folder]: names }));
}
