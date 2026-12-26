import { memo } from "react";
import { LABEL } from "./Card";
import { Icon } from "./Icons";
import type { Item } from "./item";
import { t } from "./language";
import type { Spot } from "./Menu";
import { shortClock } from "./text";

type Props = {
  item: Item;
  current: boolean;
  ticked: boolean;
  /** Something about the file needs a look before the upload. */
  check: boolean;
  onSelect: (id: number) => void;
  /** With Shift also everything between this file and the last one. */
  onTick: (id: number, range: boolean) => void;
  onView: (id: number) => void;
  onMenu: (id: number, at: Spot) => void;
};

/** One file in the grid. Its texts and tools are in the panel on the right. */
export const Tile = memo(function Tile({ item, current, ticked, check, onSelect, onTick, onView, onMenu }: Props) {
  const { status } = item;
  const working = status === "loading" || status === "describing" || status === "saving";
  const state = item.out ? t("Left out") : t(LABEL[status]);
  return (
    <div className={`cell ${ticked ? "ticked" : ""}`}>
      <button
        id={`file-${item.id}`}
        className={`tile ${item.out ? "out" : ""} ${working ? "working" : ""}`}
        aria-label={item.name}
        aria-pressed={current}
        title={item.name}
        onClick={(e) => (e.ctrlKey || e.shiftKey ? onTick(item.id, e.shiftKey) : onSelect(item.id))}
        onContextMenu={(e) => {
          e.preventDefault();
          e.stopPropagation();
          onMenu(item.id, { x: e.clientX, y: e.clientY });
        }}
        onDoubleClick={() => item.thumb && onView(item.id)}
      >
        <span className="thumb">
          {item.thumb && <img src={item.thumb} alt="" />}
          {item.kind === "video" && item.info && <span className="badge"><Icon name="play" /> {shortClock(item.info.duration)}</span>}
          {check && <span className="alert" title={t("Needs a look")}><Icon name="alert" /></span>}
        </span>
        <span className="name">{item.name}</span>
        <span className={`status ${item.out ? "" : status}`}>{status === "saved" && !item.out && <Icon name="check" />}{state}</span>
      </button>
      <label className="tick" title={t("Select")}>
        <input type="checkbox" aria-label={t("Select {name}", { name: item.name })} checked={ticked} onChange={(e) => onTick(item.id, (e.nativeEvent as MouseEvent).shiftKey)} />
      </label>
    </div>
  );
});
