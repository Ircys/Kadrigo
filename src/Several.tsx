import type { Categories } from "./api";
import { CategoryPicker } from "./Card";
import { Icon } from "./Icons";
import { isBlank, licenseOf, type Draft, type Item, type Shared } from "./item";
import { t } from "./language";
import { NOWHERE, type License, type Place } from "./license";

type Props = {
  items: Item[];
  /** The described file that the others can copy from. */
  source?: Item;
  shared: Shared;
  categories: Categories;
  busy: boolean;
  /** The AI is set up. */
  ready: boolean;
  templates: React.ReactNode;
  keywords: React.ReactNode;
  onNote: (note: string) => void;
  onCopy: (from: Item) => void;
  onCategories: (change: Partial<Draft>) => void;
  onLicense: (license: License) => void;
  onPlace: (change: Partial<Place>) => void;
  onClear: () => void;
};

/** What the files have in common, or nothing when they differ. */
function common<T>(values: T[]): T | undefined {
  return values.every((value) => String(value) === String(values[0])) ? values[0] : undefined;
}

/** Changes the ticked files together. It takes the place of a single file on the right. */
export function Several({ items, source, shared, categories, busy, ready, templates, keywords, onNote, onCopy, onCategories, onLicense, onPlace, onClear }: Props) {
  const described = items.filter((i) => i.info && i.draft && !isBlank(i.draft));
  const kind = common(items.map((i) => i.kind));
  const license = common(items.map((i) => licenseOf(i, shared)));
  const adobe = common(described.map((i) => i.draft!.adobe));
  const shutterstock = common(described.map((i) => i.draft!.shutterstock));
  const note = common(items.map((i) => i.note ?? ""));
  const placeOf = (name: keyof Place) => common(items.map((i) => i.place?.[name] ?? NOWHERE[name]));
  const field = (name: "city" | "country") => ({
    value: placeOf(name) ?? "",
    placeholder: placeOf(name) === undefined ? t("Different") : shared.place[name] || t(name === "city" ? "City" : "Country"),
    onChange: (e: React.ChangeEvent<HTMLInputElement>) => onPlace({ [name]: e.target.value }),
  });

  return (
    <div className="panel">
      <section className="section">
        <p className="hint">{t("The changes and the tools at the bottom apply only to the selected files.")}</p>
        {source && items.length > 1 && (
          <button className="copy" disabled={busy} title={t("Copies the title, description, keywords and categories")} onClick={() => onCopy(source)}>
            <Icon name="copy" /> {t("Copy the description from {name} to the others", { name: source.name })}
          </button>
        )}
        <button className="link" onClick={onClear}>{t("Clear selection")}</button>
      </section>
      <section className="section">
        <h3>{t("License")}</h3>
        <fieldset className="segments" disabled={busy} aria-label={t("License")}>
          <label><input type="radio" checked={license === "commercial"} onChange={() => onLicense("commercial")} /> {t("Commercial")}</label>
          <label><input type="radio" checked={license === "editorial"} onChange={() => onLicense("editorial")} /> {t("Editorial")}</label>
        </fieldset>
        {license === "editorial" && (
          <fieldset className="place" disabled={busy}>
            <input aria-label={t("City")} {...field("city")} />
            <input aria-label={t("Country")} {...field("country")} />
            <input aria-label={t("Date")} title={t("Leave empty to use the date from each file")} type="date" value={placeOf("date") ?? ""} onChange={(e) => onPlace({ date: e.target.value })} />
          </fieldset>
        )}
      </section>
      {ready && (
        <section className="section">
          <label className="field">
            <span>{t("Note for the AI about these files")}</span>
            <textarea rows={2} disabled={busy} placeholder={note === undefined ? t("Different notes. Typing replaces them.") : ""} value={note ?? ""} onChange={(e) => onNote(e.target.value)} />
          </label>
        </section>
      )}
      {templates}
      {described.length > 0 && keywords}
      {described.length > 0 && shared.agencies.some((agency) => agency === "adobe" || agency === "shutterstock") && (
        <section className="section">
          <h3>{t("Categories")}</h3>
          <fieldset disabled={busy}>
            <CategoryPicker
              draft={{ adobe: adobe ?? null, shutterstock: shutterstock ?? [] }}
              blank={adobe === undefined || shutterstock === undefined ? t("Different") : t("None")}
              others={false}
              adobe={shared.agencies.includes("adobe") ? categories.adobe : []}
              shutterstock={kind && shared.agencies.includes("shutterstock") ? categories[kind] : []}
              onEdit={onCategories}
            />
          </fieldset>
        </section>
      )}
    </div>
  );
}
