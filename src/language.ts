/**
 * The language of the app. Texts are written in English where they are used, and `pl.ts` has their Polish versions.
 * A text that is missing there does not compile.
 */
import { Fragment, createElement, type ReactNode } from "react";
import { errors, pl } from "./pl";

export type Language = "en" | "pl";
export const LANGUAGES: [Language, string][] = [["en", "English"], ["pl", "Polski"]];
export type Text = keyof typeof pl;
type Values = Record<string, string | number>;

const chosen = localStorage.getItem("language");
/** The choice of the user, or else the language of Windows. */
export const language: Language = LANGUAGES.find(([id]) => id === chosen)?.[0] ?? (navigator.language.startsWith("pl") ? "pl" : "en");
document.documentElement.lang = language;

/** Every text is made once, so another language needs a fresh start of the window. */
export function changeLanguage(next: Language) {
  localStorage.setItem("language", next);
  location.reload();
}

/** Which word fits the number: 1 file, 2 files; 1 plik, 2 pliki, 5 plików, 22 pliki. */
const FORMS: Partial<Record<Intl.LDMLPluralRule, number>> = language === "pl" ? { one: 0, few: 1 } : { one: 0 };
const plural = new Intl.PluralRules(language);
const form = (n: number, words: string[]) => words[FORMS[plural.select(n)] ?? words.length - 1];

/** Fills in `{name}`, and `{n:file|files}` with the word that fits the number `n`. */
const fill = (text: string, values: Values) =>
  text.replace(/\{(\w+)(?::([^}]*))?\}/g, (_, name: string, words?: string) => (words ? form(Number(values[name]), words.split("|")) : String(values[name])));

export const t = (text: Text, values: Values = {}) => fill(language === "pl" ? pl[text] : text, values);

/** The same for sentences with a button or bold words inside. */
export function rich(text: Text, inside: Record<string, ReactNode>) {
  const parts = (language === "pl" ? pl[text] : text).split(/\{(\w+)\}/);
  return parts.map((part, i) => createElement(Fragment, { key: i }, i % 2 ? inside[part] : part));
}

const escaped = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
const patterns = Object.entries(errors).map(([from, to]) => {
  const names = [...from.matchAll(/\{(\w+)\}/g)].map((match) => match[1]);
  return { names, to, whole: new RegExp(`^${from.split(/\{\w+\}/).map(escaped).join("([^]*?)")}$`) };
});

/** What the other part of the app says: errors, names of categories and formats. Unknown texts stay as they are. */
export function said(text: string): string {
  if (language === "en") return text;
  for (const { names, to, whole } of patterns) {
    const found = text.match(whole);
    if (found) return fill(to, Object.fromEntries(names.map((name, i) => [name, said(found[i + 1])])));
  }
  return text;
}

/** A number the way it is written in this language. */
export const number = (value: number, most = 1, least = 0) => value.toLocaleString(language, { minimumFractionDigits: least, maximumFractionDigits: most });
