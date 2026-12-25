import { memo } from "react";
import { agenciesOf, namesOf, type AgencyId } from "./agencies";
import type { Categories, Saving } from "./api";
import { Icon } from "./Icons";
import { brandsOf, copyOf, isBlank, licenseOf, LIMITS, limitsOf, placeOf, prefixOf, problemOf, releaseOf, tooFew, type Draft, type Item, type Shared, type Status } from "./item";
import { NOWHERE, type License, type Place } from "./license";
import { details, parseKeywords, shortClock, size } from "./text";

export const LABEL: Record<Status, string> = {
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
  canCheck: boolean;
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
  onRetouch: (id: number) => void;
  onCheck: (id: number) => void;
  onClean: (id: number) => void;
  onLeaveOut: (id: number, out: boolean) => void;
  onUploaded: (ids: number[], agency: AgencyId, on: boolean) => void;
  /** About other files on the list that agencies could take for the same one. */
  warning: string;
  /** Only when the file was made from another one that has texts. */
  onCopy?: (id: number) => void;
};

export const Card = memo(function Card({ item, at, of, onStep, shared, saving, categories, ready, canCheck, busy, onEdit, onSet, onNote, onHideBrands, onHidePerson, onDescribe, onView, onTrim, onRetouch, onCheck, onClean, onLeaveOut, onUploaded, warning, onCopy }: Props) {
  const { draft, status } = item;
  const locked = status === "describing" || status === "saving";
  const problem = draft && !isBlank(draft) && (status === "ready" || status === "described") ? problemOf(item, shared) : "";
  const editorial = licenseOf(item, shared) === "editorial";
  const brands = brandsOf(item, shared);
  const clean = brands.length > 0 && item.check?.clean;
  const limits = limitsOf(item, shared, saving.convert);
  const few = draft && tooFew(draft, shared.agencies);
  const copy = copyOf(item, saving);
  const prefix = prefixOf(item, shared);
  const place = placeOf(item, shared);
  const setPlace = (change: Partial<Place>) => onSet(item.id, { place: { ...NOWHERE, ...item.place, ...change } });
  const edit = (change: Partial<Draft>) => onEdit(item.id, { ...draft!, ...change });

  const preview = (
    <>
      <div className="steps">
        <span className="hint">{at >= 0 ? `${at + 1} of ${of}` : ""}</span>
        <button className="quiet square" disabled={at <= 0} aria-label="Previous file" title="Previous file (Page Up)" onClick={() => onStep(-1)}><Icon name="back" /></button>
        <button className="quiet square" disabled={at < 0 || at === of - 1} aria-label="Next file" title="Next file (Page Down)" onClick={() => onStep(1)}><Icon name="forward" /></button>
      </div>
      <div className="frame">
        {item.thumb && (
          <button aria-label={`Enlarge ${item.name}`} onClick={() => onView(item.id)}>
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
          <p className="hint">Left out. It is neither described nor saved.</p>
          <button disabled={busy} onClick={() => onLeaveOut(item.id, false)}>Put back</button>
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
          <span className={`status ${problem ? "" : status}`}>{problem || LABEL[status]}</span>
        </header>
        <p className="hint">
          {item.kind === "photo" ? "Photo" : "Clip"} · {size(item.size)}
          {item.info && ` · ${details(item.info, item.kind)}`}
        </p>
        {copy && <p className="hint">Copy: {copy}</p>}
        {item.error && <p className="error" role="alert">{item.error}</p>}
        {item.info && (
          <fieldset className="tools" disabled={busy}>
            {onCopy && (!draft || isBlank(draft)) && (
              <button title={item.origin} onClick={() => onCopy(item.id)}><Icon name="copy" /> Copy from original</button>
            )}
            {ready && (
              <button onClick={() => onDescribe(item.id)}>
                <Icon name="again" /> {!draft || isBlank(draft) ? "Describe with AI" : "Describe again"}
              </button>
            )}
            {canCheck && !editorial && <button onClick={() => onCheck(item.id)}><Icon name="search" /> Check for brands</button>}
            {item.kind === "video" && <button onClick={() => onTrim(item.id)}><Icon name="trim" /> Trim</button>}
            <button onClick={() => onRetouch(item.id)}><Icon name="retouch" /> Retouch</button>
            <button title="Saves a copy without any texts, camera, date and place. The original stays as it is" onClick={() => onClean(item.id)}><Icon name="clean" /> Remove metadata</button>
            <button aria-label={`Leave out ${item.name}`} title="The file stays in its folder" onClick={() => onLeaveOut(item.id, true)}><Icon name="leave" /> Leave out</button>
          </fieldset>
        )}
        {(warning || limits.length > 0 || brands.length > 0 || releaseOf(item, shared)) && (
          <div className="warnings">
            {warning && <p className="limit">{warning}</p>}
            {limits.map((limit) => <p key={limit} className="limit">{limit}</p>)}
            {brands.length > 0 && (
              <div className="brands">
                <p>Check before selling as commercial: {brands.join("; ")}</p>
                <button className="link" onClick={() => onHideBrands(item.id)}>Hide</button>
              </div>
            )}
            {releaseOf(item, shared) && (
              <div className="brands">
                <p>Shows a recognizable person. A commercial file needs a signed model release</p>
                <button className="link" onClick={() => onHidePerson(item.id)}>Hide</button>
              </div>
            )}
          </div>
        )}
        {!editorial && item.check && !brands.length && <p className="hint">No brands found</p>}
        {clean && (
          <p>
            No brands from {shortClock(clean[0])} to {shortClock(clean[1])}.{" "}
            {!busy && <button className="link" onClick={() => onTrim(item.id, clean)}>Trim to this part</button>}
          </p>
        )}
        {draft && (
          <fieldset disabled={locked}>
            <Field label="Title" used={draft.title.length} max={LIMITS.title}>
              <input value={draft.title} onChange={(e) => edit({ title: e.target.value })} />
            </Field>
            <Field label="Description" used={prefix.length + draft.description.length} max={LIMITS.description} few={few?.description}>
              {prefix && <span className="prefix">{prefix}</span>}
              <textarea value={draft.description} onChange={(e) => edit({ description: e.target.value })} />
            </Field>
            <Field label="Keywords" used={parseKeywords(draft.keywords).length} max={LIMITS.keywords} few={few?.keywords}>
              <textarea value={draft.keywords} onChange={(e) => edit({ keywords: e.target.value })} />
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
          <fieldset className="license" disabled={locked || busy}>
            <select
              aria-label="License"
              value={editorial ? "editorial" : "commercial"}
              onChange={(e) => onSet(item.id, { license: e.target.value as License })}
            >
              <option value="commercial">Commercial</option>
              <option value="editorial">Editorial</option>
            </select>
            {editorial && (
              <>
                <input aria-label="City" placeholder={shared.place.city || "City"} value={item.place?.city ?? ""} onChange={(e) => setPlace({ city: e.target.value })} />
                <input aria-label="Country" placeholder={shared.place.country || "Country"} value={item.place?.country ?? ""} onChange={(e) => setPlace({ country: e.target.value })} />
                <input aria-label="Date" type="date" value={place.date} onChange={(e) => setPlace({ date: e.target.value })} />
              </>
            )}
            {ready && <input className="about" placeholder={`Note for the AI about this ${item.kind === "photo" ? "photo" : "clip"}`} aria-label={`Note for the AI about ${item.name}`} value={item.note ?? ""} onChange={(e) => onNote(item.id, e.target.value)} />}
          </fieldset>
        )}
        {(status === "saved" || !!item.uploaded?.length) && shared.agencies.length > 0 && (
          <fieldset className="uploaded" disabled={busy}>
            <legend>Uploaded to</legend>
            {agenciesOf(shared.agencies).map((agency) => (
              <label key={agency.id}>
                <input type="checkbox" checked={!!item.uploaded?.includes(agency.id)} onChange={(e) => onUploaded([item.id], agency.id, e.target.checked)} /> {namesOf([agency])}
              </label>
            ))}
          </fieldset>
        )}
      </div>
    </article>
  );
});

function Field(props: { label: string; used: number; max: number; few?: string; children: React.ReactNode }) {
  const over = props.used > props.max;
  return (
    <label className="field">
      <span>
        {props.label}
        <span className={over ? "over" : "hint"}>
          {props.few && <span className="limit">{props.few} · </span>}
          {props.used} / {props.max}
          {over && ", too long"}
        </span>
      </span>
      {props.children}
    </label>
  );
}

/** Empty lists belong to agencies that were not chosen. */
type PickerProps = { others: boolean; draft: Draft; adobe: string[]; shutterstock: string[]; onEdit: (change: Partial<Draft>) => void };

function CategoryPicker({ others, draft, adobe, shutterstock, onEdit }: PickerProps) {
  const [first = "", second = ""] = draft.shutterstock;
  const pick = (names: string[]) => onEdit({ shutterstock: [...new Set(names.filter(Boolean))] });
  const options = shutterstock.map((name) => <option key={name}>{name}</option>);
  if (!adobe.length && !shutterstock.length) return null;
  return (
    <div className="categories">
      {adobe.length > 0 && (
        <label>
          <span>Adobe Stock category</span>
          <select value={draft.adobe ?? ""} onChange={(e) => onEdit({ adobe: Number(e.target.value) || null })}>
            <option value="">None</option>
            {adobe.map((name, i) => <option key={name} value={i + 1}>{name}</option>)}
          </select>
        </label>
      )}
      {shutterstock.length > 0 && (
        <>
          <label>
            <span>Shutterstock categories</span>
            <select value={first} onChange={(e) => pick([e.target.value, second])}>
              <option value="">None</option>
              {options}
            </select>
          </label>
          <select aria-label="Second Shutterstock category" value={second} disabled={!first} onChange={(e) => pick([first, e.target.value])}>
            <option value="">None</option>
            {options}
          </select>
        </>
      )}
      {others && <p className="hint">Only Adobe Stock and Shutterstock take categories from their CSV files</p>}
    </div>
  );
}
