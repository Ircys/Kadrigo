import { useLayoutEffect, useRef, useState } from "react";
import { Icon, type IconName } from "./Icons";

export type Action = { icon: IconName; label: string; title?: string; disabled?: boolean; run: () => void };
/** A place in the window, in pixels. With `above`, the menu ends there when it does not fit below. */
export type Spot = { x: number; y: number; above?: number };

/** Opens under the mouse or under a button. A line separates the groups. */
export function Menu({ at, label, groups, onClose }: { at: Spot; label: string; groups: Action[][]; onClose: () => void }) {
  const box = useRef<HTMLDivElement>(null);
  const [spot, setSpot] = useState(at);

  useLayoutEffect(() => {
    const before = document.activeElement as HTMLElement | null;
    const { width, height } = box.current!.getBoundingClientRect();
    const lowest = innerHeight - height - 8;
    const y = at.y > lowest && at.above ? at.above - height : Math.min(at.y, lowest);
    setSpot({ x: Math.max(8, Math.min(at.x, innerWidth - width - 8)), y: Math.max(8, y) });
    box.current!.focus();
    return () => before?.focus();
  }, [at]);

  function onKeyDown(e: React.KeyboardEvent) {
    e.stopPropagation();
    if (e.key === "Escape" || e.key === "Tab") {
      e.preventDefault();
      onClose();
    }
    const by = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (!by) return;
    e.preventDefault();
    const buttons = [...box.current!.querySelectorAll<HTMLElement>("button:not(:disabled)")];
    const now = buttons.indexOf(document.activeElement as HTMLElement);
    buttons[now < 0 ? (by > 0 ? 0 : buttons.length - 1) : (now + by + buttons.length) % buttons.length]?.focus();
  }

  return (
    <div className="menu-back" onPointerDown={(e) => e.target === e.currentTarget && onClose()} onContextMenu={(e) => (e.preventDefault(), onClose())}>
      <div className="menu" role="menu" aria-label={label} tabIndex={-1} ref={box} style={{ left: spot.x, top: spot.y }} onKeyDown={onKeyDown}>
        {groups.filter((group) => group.length).map((group) => (
          <div key={group[0].label} role="group">
            {group.map((action) => (
              <button key={action.label} role="menuitem" title={action.title} disabled={action.disabled} onClick={() => (onClose(), action.run())}>
                <Icon name={action.icon} /> {action.label}
              </button>
            ))}
          </div>
        ))}
      </div>
    </div>
  );
}

/** Where a menu opens when its button is clicked. */
export const under = (button: HTMLElement): Spot => {
  const { left, top, bottom } = button.getBoundingClientRect();
  return { x: left, y: bottom + 4, above: top - 4 };
};
