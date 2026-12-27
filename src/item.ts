import { agenciesOf, agencyLimits, namesOf, type AgencyId } from "./agencies";
import type { Check, Entry, Info, Kind, Meta, PastEntry, Picked, Saving, ScanItem } from "./api";
import { dateline, mergePlace, missingPlace, NOWHERE, type License, type Place } from "./license";
import { faultsOf } from "./faults";
import { said, t, type Text } from "./language";
import { parseKeywords } from "./text";

/** The same limits as in crates/core/src/meta.rs. */
export const LIMITS = { title: 70, description: 200, keywords: 49 };

export type Status = "loading" | "ready" | "describing" | "described" | "saving" | "saved" | "error";
export type Draft = { title: string; description: string; keywords: string } & Picked;
export type Item = Omit<ScanItem, "past" | "seen"> & {
  status: Status;
  info?: Info;
  thumb?: string;
  draft?: Draft;
  error?: string;
  /** Set only when the file differs from the rest of the folder. */
  license?: License;
  place?: Place;
  /** Logos and texts noticed by the AI. */
  brands?: string[];
  /** Somebody can be recognized. */
  person?: boolean;
  /** Set after a closer look for brands. */
  check?: Check | null;
  /** Name of the file this one was made from. */
  origin?: string;
  /** What the user tells the AI about this file only. */
  note?: string;
  /** Keywords from templates. The next description gets them too. */
  extra?: string;
  /** Left out by the user: it is neither described nor saved. */
  out?: boolean;
};
/** Something that agencies may refuse, with the similar files if there are any. */
export type Warning = { text: string; near: number[] };
export type Shared = { license: License; place: Place; agencies: AgencyId[] };

export const BLANK: Draft = { title: "", description: "", keywords: "", adobe: null, shutterstock: [] };
export const toDraft = ({ title, description, keywords, adobe, shutterstock }: Meta & Picked): Draft => ({
  title,
  description,
  keywords: keywords.join(", "),
  adobe,
  shutterstock,
});

export const licenseOf = (item: Item, shared: Shared) => item.license ?? shared.license;
export const placeOf = (item: Item, shared: Shared) => mergePlace(item.place ?? NOWHERE, shared.place, item.info?.date ?? undefined);
/** Place and date in front of the description; empty for commercial files. */
export const prefixOf = (item: Item, shared: Shared) =>
  licenseOf(item, shared) === "editorial" ? dateline(placeOf(item, shared)) : "";

export function toEntry(item: Item, shared: Shared): Entry {
  const draft = item.draft ?? BLANK;
  const license = licenseOf(item, shared);
  const place = license === "editorial" ? placeOf(item, shared) : NOWHERE;
  return { ...draft, keywords: parseKeywords(draft.keywords), license, brands: item.brands ?? [], person: item.person ?? false, check: item.check ?? null, origin: item.origin ?? "", dateline: prefixOf(item, shared), ...place };
}

/** Puts the texts from an earlier session back. */
export function restore(past: PastEntry): Pick<Item, "draft" | "license" | "place" | "brands" | "person" | "check" | "origin"> {
  const draft = toDraft(past);
  return {
    draft: isBlank(draft) ? undefined : draft,
    brands: past.brands,
    person: past.person,
    check: past.check,
    origin: past.origin,
    license: past.license,
    place: { city: past.city, country: past.country, date: past.date },
  };
}

/** Items by the text that `of` returns. A photo and a clip never share a group, because they do not compete. */
function group(items: Item[], of: (item: Item) => string | undefined) {
  const groups = new Map<string, Item[]>();
  for (const item of items) {
    const text = of(item);
    if (!text) continue;
    const key = `${item.kind} ${text}`;
    if (!groups.get(key)?.push(item)) groups.set(key, [item]);
  }
  return (kind: Kind, text = "") => groups.get(`${kind} ${text}`) ?? [];
}

/** Warnings for files that agencies could refuse because of another one on the list. `alikes` holds similar pictures. */
export function repeats(items: Item[], alikes: Record<number, number[]>) {
  const title = (item: Item) => item.draft?.title.trim().toLowerCase();
  const byId = new Map(items.map((item) => [item.id, item]));
  const named = group(items, (item) => item.name);
  const made = group(items, (item) => item.origin);
  const titled = group(items, title);
  const warnings = new Map<number, Warning>();
  for (const item of items) {
    const { id, kind } = item;
    const alike = (alikes[id] ?? []).flatMap((other) => byId.get(other) ?? []).filter((other) => other.kind === kind);
    const near = [...new Set([...named(kind, item.origin), ...made(kind, item.name), ...alike])];
    const twin = titled(kind, title(item)).find((other) => other !== item);
    if (near.length === 1) warnings.set(id, { text: t("Looks almost the same as {name}. Agencies may accept only one of them.", { name: near[0].name }), near: [near[0].id] });
    else if (near.length) warnings.set(id, { text: t("Looks almost the same as {name} and {n} more. Agencies may accept only one of them.", { name: near[0].name, n: near.length - 1 }), near: near.map((one) => one.id) });
    else if (twin) warnings.set(id, { text: t("Has the same title as {name}. Agencies may refuse files with identical descriptions.", { name: twin.name }), near: [] });
  }
  return warnings;
}

export const missing = (draft: Draft) => [
  ...(draft.title.trim() ? [] : [t("title")]),
  ...(draft.description.trim() ? [] : [t("description")]),
  ...(parseKeywords(draft.keywords).length ? [] : [t("keywords")]),
];
/** Shutterstock refuses shorter descriptions. */
const LEAST_WORDS = 5;
/** Texts that some of the chosen agencies refuse as too short. Empty ones are reported as missing. */
export function tooFew(draft: Draft, ids: AgencyId[]) {
  const words = draft.description.split(/\s+/).filter(Boolean).length;
  const keywords = parseKeywords(draft.keywords).length;
  const strict = agenciesOf(ids).filter((agency) => keywords < agency.keywords[0]);
  const least = Math.max(...strict.map((agency) => agency.keywords[0]));
  return {
    description: words > 0 && words < LEAST_WORDS && ids.includes("shutterstock") ? t("Shutterstock needs at least {n} words", { n: LEAST_WORDS }) : "",
    keywords: keywords > 0 && strict.length ? t("at least {n} for {names}", { n: least, names: namesOf(strict) }) : "",
  };
}
export const isBlank = (draft: Draft) => missing(draft).length === 3;
/** Brands matter only in commercial files. */
export const brandsOf = (item: Item, shared: Shared) =>
  licenseOf(item, shared) === "commercial" ? (item.brands ?? []) : [];
/** Nor does an editorial file need a release from the people in it. */
export const releaseOf = (item: Item, shared: Shared) => licenseOf(item, shared) === "commercial" && !!item.person;
/** Why the file cannot be saved yet, or an empty text. */
export function problemOf(item: Item, shared: Shared) {
  const draft = item.draft ?? BLANK;
  const lacks = [...missing(draft), ...(licenseOf(item, shared) === "editorial" ? missingPlace(placeOf(item, shared)).map((name) => t(name)) : [])];
  if (lacks.length) return t("Missing: {list}", { list: lacks.join(", ") });
  const long = [
    ...(draft.title.trim().length > LIMITS.title ? [t("title")] : []),
    ...((prefixOf(item, shared) + draft.description.trim()).length > LIMITS.description ? [t("description")] : []),
  ];
  return long.length ? t("Too long: {list}", { list: long.join(", ") }) : "";
}

/** What the copy will be converted to, if anything. */
export const fixOf = ({ info }: Item, convert: boolean) => (info?.fix && (convert || info.fix.must) ? said(info.fix.label) : "");
/** Name and format of the copy, when they differ from the original. */
export const copyOf = (item: Item, { short, convert }: Saving) => {
  const fix = fixOf(item, convert);
  const name = (fix && item.remade) || (short && item.short);
  return [name, fix].filter(Boolean).join(" · ");
};
export const limitsOf = (item: Item, shared: Shared, convert: boolean) => [
  ...(item.info?.damaged ? [item.kind === "photo" ? t("Looks damaged. Part of the photo cannot be read") : t("Looks damaged. Part of the clip cannot be read")] : []),
  ...(item.info?.blurred ? [t("Looks out of focus. Agencies refuse such files")] : []),
  ...(item.info ? agencyLimits(shared.agencies, item.info, item.kind, item.size, item.name, !!fixOf(item, convert)) : []),
];

/** Without accents and capital letters. The Polish ł is not an l with an accent. */
const plain = (text: string) => text.toLowerCase().replaceAll("ł", "l").normalize("NFD").replace(/\p{M}/gu, "");
/** Whether a file has all the words, in its name or in its texts. */
export function finds(text: string) {
  const words = plain(text).split(/\s+/).filter(Boolean);
  return ({ name, draft }: Item) => {
    const all = plain([name, draft?.title, draft?.description, draft?.keywords].join(" "));
    return words.every((word) => all.includes(word));
  };
}

/** Parts of a long list that can be shown on their own. */
export const VIEWS = ["All", "Not described", "To check", "Ready to save", "Saved", "Left out"] as const satisfies Text[];
export type View = (typeof VIEWS)[number];
export function viewsOf(item: Item, shared: Shared, convert: boolean, warning?: Warning): View[] {
  if (item.out) return ["All", "Left out"];
  const described = !!item.draft && !isBlank(item.draft);
  const problem = described && problemOf(item, shared);
  const limits = limitsOf(item, shared, convert);
  const faults = faultsOf(item).length > 0;
  const few = described && Object.values(tooFew(item.draft!, shared.agencies)).some(Boolean);
  return [
    "All",
    ...(described || !item.info ? [] : ["Not described" as const]),
    ...(item.error || faults || problem || few || warning || limits.length || brandsOf(item, shared).length || releaseOf(item, shared) ? ["To check" as const] : []),
    ...(described && !problem && item.status !== "saved" ? ["Ready to save" as const] : []),
    ...(item.status === "saved" ? ["Saved" as const] : []),
  ];
}
