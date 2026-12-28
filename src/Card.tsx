import { memo, useState } from "react";
import type { Categories, Picked, Saving } from "./api";
import { faultName, faultsOf } from "./faults";
import { Icon } from "./Icons";
import { Keywords } from "./Keywords";
import { said, t, type Text } from "./language";
import { brandsOf, copyOf, isBlank, licenseOf, LIMITS, limitsOf, placeOf, prefixOf, problemOf, releaseOf, tooFew, type Draft, type Item, type Shared, type Warning, type Status } from "./item";
import { under, type Spot } from "./Menu";
import { NOWHERE, type License, type Place } from "./license";
import { details, parseKeywords, shortClock, size } from "./text";

export const LABEL: Record<Status, Text> = {
  loading: "Loading…",
  ready: "Not described yet",
  describing: "Describing…",
  described: "Ready to save",
  saving: "Saving…",
  saved: "Saved",
  error: "Error",
};

type Props = {
  item: Item;
  /** Its place on the shown list, or -1 when the list does not have it. */
  at: number;
  of: number;
  onStep: (by: number) => void;
  ready: boolean;
  busy: boolean;
  shared: Shared;
  saving: Saving;
  categories: Categories;
  onEdit: (id: number, draft: Draft) => void;
  onSet: (id: number, change: Pick<Item, "license" | "place">) => void;
  onNote: (id: number, note: string) => void;
  onHideBrands: (id: number) => void;
  onHidePerson: (id: number) => void;
  onDescribe: (id: number) => void;
  onView: (id: number) => void;
  onTrim: (id: number, part?: [number, number]) => void;
  onMenu: (id: number, at: Spot) => void;
  onLeaveOut: (id: number, out: boolean) => void;
  /** About other files on the list that agencies could take for the same one. */
  warning?: Warning;
  /** The user is fine with what the check found. */
  onAccept: (id: number) => void;
  onCompare: (ids: number[]) => void;
  /** Only when the file was made from another one that has texts. */
  onCopy?: (id: number) => void;
};

export const Card = memo(function Card({ item, at, of, onStep, shared, saving, categories, ready, busy, onEdit, onSet, onNote, onHideBrands, onHidePerson, onDescribe, onView, onTrim, onMenu, onLeaveOut, warning, onAccept, onCompare, onCopy }: Props) {
  const { draft, status } = item;
  const [unfolded] = useState(licenseOf(item, shared) === "editorial" || !!item.license || !!item.note);
  const locked = status === "describing" || status === "saving";
  const problem = draft && !isBlank(draft) && (status === "ready" || status === "described") ? problemOf(item, shared) : "";
  const editorial = licenseOf(item, shared) === "editorial";
  const brands = brandsOf(item, shared);
  const clean = brands.length > 0 && item.check?.clean;
  const limits = limitsOf(item, shared, saving.convert);
  const few = draft && tooFew(draft, shared.agencies);
  const copy = copyOf(item, saving);
  const faults = faultsOf(item);
  const prefix = prefixOf(item, shared);
  const place = placeOf(item, shared);
  const setPlace = (change: Partial<Place>) => onSet(item.id, { place: { ...NOWHERE, ...item.place, ...change } });
  const edit = (change: Partial<Draft>) => onEdit(item.id, { ...draft!, ...change });

  const preview = (
    <>
      <div className="steps">
        <span className="hint">{at >= 0 ? t("{n} of {total}", { n: at + 1, total: of }) : ""}</span>
        <button className="quiet square" disabled={at <= 0} aria-label={t("Previous file")} title={t("Previous file (Page Up)")} onClick={() => onStep(-1)}><Icon name="back" /></button>
        <button className="quiet square" disabled={at < 0 || at === of - 1} aria-label={t("Next file")} title={t("Next file (Page Down)")} onClick={() => onStep(1)}><Icon name="forward" /></button>
      </div>
      <div className="frame">
        {item.thumb && (
          <button aria-label={t("Enlarge {name}", { name: item.name })} onClick={() => onView(item.id)}>
            <img src={item.thumb} alt="" />
          </button>
        )}
      </div>
    </>
  );

  if (item.out) {
    return (
      <article className="card out">
        {preview}
        <div className="body">
          <h3 title={item.name}>{item.name}</h3>
          <p className="hint">{t("Left out. It is neither described nor saved.")}</p>
          <button disabled={busy} onClick={() => onLeaveOut(item.id, false)}>{t("Put back")}</button>
        </div>
      </article>
    );
  }
  return (
    <article className="card">
      {preview}
      <div className="body">
        <header>
          <h3 title={item.name}>{item.name}</h3>
          <span className={`status ${problem ? "" : status}`}>{problem || t(LABEL[status])}</span>
        </header>
        <p className="hint">
          {item.kind === "photo" ? t("Photo") : t("Clip")} · {size(item.size)}
          {item.info && ` · ${details(item.info, item.kind)}`}
        </p>
        {copy && <p className="hint">{t("Copy: {name}", { name: copy })}</p>}
        {item.error && <p className="error" role="alert">{said(item.error)}</p>}
        {item.info && (
          <fieldset className="tools" disabled={busy}>
            {onCopy && (!draft || isBlank(draft)) && (
              <button title={item.origin} onClick={() => onCopy(item.id)}><Icon name="copy" /> {t("Copy from original")}</button>
            )}
            {ready && (
              <button onClick={() => onDescribe(item.id)}>
                <Icon name="again" /> {!draft || isBlank(draft) ? t("Describe with AI") : t("Describe again")}
              </button>
            )}
            <button aria-haspopup="menu" onClick={(e) => onMenu(item.id, under(e.currentTarget))}><Icon name="more" /> {t("More tools")}</button>
          </fieldset>
        )}
        {(warning || faults.length > 0 || limits.length > 0 || brands.length > 0 || releaseOf(item, shared)) && (
          <div className="warnings">
            {warning && (
              <div className="brands">
                <p>{warning.text}</p>
                {warning.near.length > 0 && <button className="link" onClick={() => onCompare([item.id, ...warning.near])}>{t("Compare")}</button>}
              </div>
            )}
            {faults.length > 0 && (
              <div className="brands">
                <p>{faults.map(faultName).join(". ")}</p>
                {!busy && <button className="link" title={t("The app will not mention it again")} onClick={() => onAccept(item.id)}>{t("It is fine")}</button>}
              </div>
            )}
            {limits.map((limit) => <p key={limit} className="limit">{limit}</p>)}
            {brands.length > 0 && (
              <div className="brands">
                <p>{t("Check before you sell it as commercial: {brands}", { brands: brands.join("; ") })}</p>
                <button className="link" onClick={() => onHideBrands(item.id)}>{t("Hide")}</button>
              </div>
            )}
            {releaseOf(item, shared) && (
              <div className="brands">
                <p>{t("Shows a recognizable person. A commercial file needs a model release.")}</p>
                <button className="link" onClick={() => onHidePerson(item.id)}>{t("Hide")}</button>
              </div>
            )}
          </div>
        )}
        {!editorial && item.check && !brands.length && <p className="hint">{t("No brands found")}</p>}
        {clean && (
          <p>
            {t("No brands from {start} to {end}.", { start: shortClock(clean[0]), end: shortClock(clean[1]) })}{" "}
            {!busy && <button className="link" onClick={() => onTrim(item.id, clean)}>{t("Trim to this part")}</button>}
          </p>
        )}
        {draft && item.info && (
          <fieldset disabled={locked}>
            <Field label={t("Title")} used={draft.title.length} max={LIMITS.title}>
              <input value={draft.title} onChange={(e) => edit({ title: e.target.value })} />
            </Field>
            <Field label={t("Description")} used={prefix.length + draft.description.length} max={LIMITS.description} few={few?.description}>
              {prefix && <span className="prefix">{prefix}</span>}
              <textarea value={draft.description} onChange={(e) => edit({ description: e.target.value })} />
            </Field>
            <Field group label={t("Keywords")} used={parseKeywords(draft.keywords).length} max={LIMITS.keywords} few={few?.keywords}>
              <Keywords value={draft.keywords} max={LIMITS.keywords} disabled={locked} onChange={(keywords) => edit({ keywords })} />
            </Field>
            <CategoryPicker
              draft={draft}
              others={shared.agencies.some((agency) => agency !== "adobe" && agency !== "shutterstock")}
              adobe={shared.agencies.includes("adobe") ? categories.adobe : []}
              shutterstock={shared.agencies.includes("shutterstock") ? categories[item.kind] : []}
              onEdit={edit}
            />
          </fieldset>
        )}
        {item.info && (
          <details className="fold" open={unfolded}>
            <summary>{ready ? t("License and note for the AI") : t("License")} <span className="hint">{editorial ? t("Editorial") : t("Commercial")}</span></summary>
            <fieldset className="license" disabled={locked || busy}>
              <select
                aria-label={t("License")}
                value={editorial ? "editorial" : "commercial"}
                onChange={(e) => onSet(item.id, { license: e.target.value as License })}
              >
                <option value="commercial">{t("Commercial")}</option>
                <option value="editorial">{t("Editorial")}</option>
              </select>
              {editorial && (
                <>
                  <input aria-label={t("City")} placeholder={shared.place.city || t("City")} value={item.place?.city ?? ""} onChange={(e) => setPlace({ city: e.target.value })} />
                  <input aria-label={t("Country")} placeholder={shared.place.country || t("Country")} value={item.place?.country ?? ""} onChange={(e) => setPlace({ country: e.target.value })} />
                  <input aria-label={t("Date")} type="date" value={place.date} onChange={(e) => setPlace({ date: e.target.value })} />
                </>
              )}
              {ready && <input className="about" placeholder={item.kind === "photo" ? t("Note for the AI about this photo") : t("Note for the AI about this clip")} aria-label={t("Note for the AI about {name}", { name: item.name })} value={item.note ?? ""} onChange={(e) => onNote(item.id, e.target.value)} />}
            </fieldset>
          </details>
        )}
      </div>
    </article>
  );
});

/** With `group` it holds more than one field, so a click on its name does not go to the first of them. */
function Field(props: { group?: boolean; label: string; used: number; max: number; few?: string; children: React.ReactNode }) {
  const over = props.used > props.max;
  const Box = props.group ? "div" : "label";
  return (
    <Box className="field">
      <span>
        {props.label}
        <span className={over ? "over" : "hint"}>
          {props.few && <span className="limit">{props.few} · </span>}
          {props.used} / {props.max}
          {over && t(", too long")}
        </span>
      </span>
      {props.children}
    </Box>
  );
}

/** Empty lists belong to agencies that were not chosen. */
type PickerProps = { others: boolean; /** Name of the empty choice. */ blank?: string; draft: Picked; adobe: string[]; shutterstock: string[]; onEdit: (change: Partial<Picked>) => void };

export function CategoryPicker({ others, blank = t("None"), draft, adobe, shutterstock, onEdit }: PickerProps) {
  const [first = "", second = ""] = draft.shutterstock;
  const pick = (names: string[]) => onEdit({ shutterstock: [...new Set(names.filter(Boolean))] });
  const options = shutterstock.map((name) => <option key={name} value={name}>{said(name)}</option>);
  if (!adobe.length && !shutterstock.length) return null;
  return (
    <div className="categories">
      {adobe.length > 0 && (
        <label>
          <span>{t("Adobe Stock category")}</span>
          <select value={draft.adobe ?? ""} onChange={(e) => onEdit({ adobe: Number(e.target.value) || null })}>
            <option value="">{blank}</option>
            {adobe.map((name, i) => <option key={name} value={i + 1}>{said(name)}</option>)}
          </select>
        </label>
      )}
      {shutterstock.length > 0 && (
        <>
          <label>
            <span>{t("Shutterstock categories")}</span>
            <select value={first} onChange={(e) => pick([e.target.value, second])}>
              <option value="">{blank}</option>
              {options}
            </select>
          </label>
          <select aria-label={t("Second Shutterstock category")} value={second} disabled={!first} onChange={(e) => pick([first, e.target.value])}>
            <option value="">{blank}</option>
            {options}
          </select>
        </>
      )}
      {others && <p className="hint">{t("Only Adobe Stock and Shutterstock read categories from the CSV")}</p>}
    </div>
  );
}
