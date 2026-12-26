/** Sets of keywords, places and notes that the user puts in with one click. */
import { read } from "./stored";

export type Template = { id: number; name: string; keywords: string; note: string; city: string; country: string };

export const readTemplates = () => read<Template[]>("templates", []);
export const storeTemplates = (list: Template[]) => localStorage.setItem("templates", JSON.stringify(list));
export const newTemplate = (): Template => ({ id: Date.now(), name: "", keywords: "", note: "", city: "", country: "" });

/** Adds a note to another one, unless it is already there. */
export const joinNotes = (note: string, added: string) => (!added.trim() || note.includes(added.trim()) ? note : [note.trim(), added.trim()].filter(Boolean).join(", "));
