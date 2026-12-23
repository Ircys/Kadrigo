/** Recently used folders, newest first. */
const NAME = "recent";
const MAX = 5;

export function recentFolders(): string[] {
  try {
    const list = JSON.parse(localStorage.getItem(NAME) ?? "[]");
    return Array.isArray(list) ? list.filter((path) => typeof path === "string") : [];
  } catch {
    return [];
  }
}

const store = (list: string[]) => localStorage.setItem(NAME, JSON.stringify(list.slice(0, MAX)));

export const rememberFolder = (path: string) => store([path, ...recentFolders().filter((p) => p !== path)]);
export const forgetFolder = (path: string) => store(recentFolders().filter((p) => p !== path));
