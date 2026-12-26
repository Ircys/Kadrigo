import { useEffect, useRef } from "react";

/** A dialog that opens at once. The browser would focus its first button, so the one marked with `data-first` gets the focus. */
export function useModal() {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const before = document.activeElement as HTMLElement | null;
    dialog.current?.showModal();
    dialog.current?.querySelector<HTMLElement>("[data-first]")?.focus();
    return () => before?.focus({ preventScroll: true });
  }, []);
  return dialog;
}
