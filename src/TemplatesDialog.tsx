import { useState } from "react";
import { t } from "./language";
import { useModal } from "./modal";
import { newTemplate, type Template } from "./templates";

type Props = { list: Template[]; onChange: (list: Template[]) => void; onClose: () => void };

/** Adds, changes and removes templates. Every change is kept right away. */
export function TemplatesDialog({ list, onChange, onClose }: Props) {
  const dialog = useModal();
  const [open, setOpen] = useState<Template>(() => list[0] ?? newTemplate());
  const known = list.some(({ id }) => id === open.id);
  const usable = open.name.trim() && [open.keywords, open.note, open.city, open.country].some((text) => text.trim());
  const field = (name: "name" | "city" | "country" | "keywords" | "note") => ({
    value: open[name],
    onChange: (e: React.ChangeEvent<HTMLInputElement | HTMLTextAreaElement>) => setOpen({ ...open, [name]: e.target.value }),
  });
  function save() {
    onChange(known ? list.map((one) => (one.id === open.id ? open : one)) : [...list, open]);
    onClose();
  }
  function remove() {
    const rest = list.filter(({ id }) => id !== open.id);
    onChange(rest);
    setOpen(rest[0] ?? newTemplate());
  }

  return (
    <dialog ref={dialog} className="templates" onClose={onClose}>
      <h2>{t("Templates")}</h2>
      <p>{t("Save what you enter often, for example the keywords and the note for a place you photograph regularly.")}</p>
      {list.length > 0 && (
        <select aria-label={t("Template")} value={known ? open.id : ""} onChange={(e) => setOpen(list.find(({ id }) => id === Number(e.target.value)) ?? newTemplate())}>
          {list.map(({ id, name }) => <option key={id} value={id}>{name}</option>)}
          <option value="">{t("New template")}</option>
        </select>
      )}
      <label className="field"><span>{t("Name")}</span><input data-first {...field("name")} /></label>
      <label className="field"><span>{t("Keywords")}</span><textarea rows={2} placeholder={t("boat, harbor")} {...field("keywords")} /></label>
      <label className="field"><span>{t("Note for the AI")}</span><textarea rows={2} placeholder={t("Baltic Sea near Łeba, September, drone")} {...field("note")} /></label>
      <div className="place">
        <input aria-label={t("City")} placeholder={t("City")} {...field("city")} />
        <input aria-label={t("Country")} placeholder={t("Country")} {...field("country")} />
      </div>
      <p className="hint">{t("The city and country are used only in editorial files.")}</p>
      <div className="actions">
        {known && <button className="quiet" onClick={remove}>{t("Delete")}</button>}
        <button onClick={onClose}>{t("Cancel")}</button>
        <button className="primary" disabled={!usable} onClick={save}>{t("Save")}</button>
      </div>
    </dialog>
  );
}
