import { useCallback, useState, type RefObject } from "react";

/** The grid is made of parts with this many rows. The browser skips whole parts that are not on the screen, which keeps thousands of files quick. */
export const ROWS = 8;
/** About how high a row is, until it has been on the screen. */
export const ROW = 200;

export const split = <T,>(all: T[], size: number) => Array.from({ length: Math.ceil(all.length / size) }, (_, i) => all.slice(i * size, (i + 1) * size));

/** How many tiles fit next to each other. Every part but the last has to be full, so that no gaps show between them. */
export function useColumns(grid: RefObject<HTMLElement | null>) {
  const [columns, setColumns] = useState(1);
  const watched = useCallback((box: HTMLElement) => {
    const count = () => setColumns(getComputedStyle(box).gridTemplateColumns.split(" ").length);
    const watch = new ResizeObserver(count);
    grid.current = box;
    count();
    watch.observe(box);
    return () => {
      grid.current = null;
      watch.disconnect();
    };
  }, [grid]);
  return [columns, watched] as const;
}
