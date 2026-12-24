/** Reads a setting that the window keeps, or gives `empty` when there is none. */
export function read<T>(name: string, empty: T): T {
  try {
    return JSON.parse(localStorage.getItem(name) ?? "") ?? empty;
  } catch {
    return empty;
  }
}
