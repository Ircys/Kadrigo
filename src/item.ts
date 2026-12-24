import type { Check, Entry, Info, Meta, PastEntry, Picked, ScanItem } from "./api";
import { dateline, mergePlace, missingPlace, NOWHERE, type License, type Place } from "./license";
import { parseKeywords } from "./text";

/** The same limits as in crates/core/src/meta.rs. */
export const LIMITS = { title: 70, description: 200, keywords: 49 };

export type Status = "loading" | "ready" | "describing" | "described" | "saving" | "saved" | "error";
export type Draft = { title: string; description: string; keywords: string } & Picked;
export type Item = Omit<ScanItem, "past"> & {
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
  /** Set after a closer look for brands. */
  check?: Check | null;
  /** Name of the file this one was made from. */
  origin?: string;
  /** Left out by the user: it is neither described nor saved. */
  out?: boolean;
};
export type Shared = { license: License; place: Place };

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
  return { ...draft, keywords: parseKeywords(draft.keywords), license, brands: item.brands ?? [], check: item.check ?? null, origin: item.origin ?? "", dateline: prefixOf(item, shared), ...place };
}

/** Puts the texts from an earlier session back. */
export function restore(past: PastEntry): Pick<Item, "draft" | "license" | "place" | "brands" | "check" | "origin"> {
  const draft = toDraft(past);
  return {
    draft: isBlank(draft) ? undefined : draft,
    brands: past.brands,
    check: past.check,
    origin: past.origin,
    license: past.license,
    place: { city: past.city, country: past.country, date: past.date },
  };
}

/** A warning when agencies could refuse the file because of another one on the list, or an empty text. */
export function repeats(item: Item, others: Item[], alike: number[]) {
  // A photo and a clip of the same thing do not compete.
  others = others.filter((o) => o.id !== item.id && o.kind === item.kind);
  const near = others.filter((o) => (alike.includes(o.id) || o.origin === item.name || item.origin === o.name));
  if (near.length === 1) return `Almost the same as ${near[0].name}. Agencies may refuse one of them.`;
  if (near.length) return `Almost the same as ${near[0].name} and ${near.length - 1} more. Agencies may refuse them.`;
  const title = item.draft?.title.trim().toLowerCase();
  const twin = title && others.find((o) => o.draft?.title.trim().toLowerCase() === title);
  return twin ? `The same title as ${twin.name}. Adobe Stock may refuse files with identical texts.` : "";
}

export const missing = (draft: Draft) => [
  ...(draft.title.trim() ? [] : ["title"]),
  ...(draft.description.trim() ? [] : ["description"]),
  ...(parseKeywords(draft.keywords).length ? [] : ["keywords"]),
];
export const isBlank = (draft: Draft) => missing(draft).length === 3;
/** Brands matter only in commercial files. */
export const brandsOf = (item: Item, shared: Shared) =>
  licenseOf(item, shared) === "commercial" ? (item.brands ?? []) : [];
/** Why the file cannot be saved yet, or an empty text. */
export function problemOf(item: Item, shared: Shared) {
  const draft = item.draft ?? BLANK;
  const lacks = [...missing(draft), ...(licenseOf(item, shared) === "editorial" ? missingPlace(placeOf(item, shared)) : [])];
  if (lacks.length) return `Missing: ${lacks.join(", ")}`;
  const long = [
    ...(draft.title.trim().length > LIMITS.title ? ["title"] : []),
    ...((prefixOf(item, shared) + draft.description.trim()).length > LIMITS.description ? ["description"] : []),
  ];
  return long.length ? `Too long: ${long.join(", ")}` : "";
}
