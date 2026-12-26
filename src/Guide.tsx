import { useState } from "react";
import { language, LANGUAGES, t, type Language } from "./language";
import { useModal } from "./modal";
import { THANKS } from "./thanks";

const PAGES = [
  {
    title: t("Welcome to Kadrigo"),
    text: [THANKS],
  },
  {
    title: t("Choose your agencies"),
    text: [t("Click Agencies and select the ones you sell on. Kadrigo will check your files against their requirements and prepare CSV files for them.")],
  },
  {
    title: t("Open a folder"),
    text: [
      t("Choose a folder with photos and clips. Subfolders are included."),
      t("The folder stays in the sidebar together with your work, even if you have not saved the copies yet."),
    ],
  },
  {
    title: t("Describe your files"),
    text: [
      t("With AI: click Set up AI, then Describe. You can use Claude, Gemini or OpenAI with your own API key, or a free model on this computer."),
      t("In the notes for the AI, say what cannot be seen in the picture, for example where it was taken. Descriptions are in English unless you ask for another language there."),
      t("Without AI: click Write myself and fill in the fields."),
    ],
  },
  {
    title: t("Commercial or editorial"),
    text: [
      t("Commercial files must not show brands, and recognizable people need a model release. The AI points out what it notices, but it can miss something."),
      t("Editorial files can show brands, events and people without a release. Fill in the city, country and date, and Kadrigo will add them to the description."),
    ],
  },
  {
    title: t("Check the descriptions"),
    text: [
      t("Read the descriptions and correct them where needed. Put the most important keywords first."),
      t("Select files with the checkbox in the corner to change several at once."),
      t("Right-click a file to trim, retouch or leave it out. The changes are saved in a new file."),
    ],
  },
  {
    title: t("Save the copies"),
    text: [
      t("Copies with descriptions go to a new folder with “- tagged” in its name. The originals stay unchanged."),
      t("Upload the files to the agency first, then the CSV from the same folder. Shutterstock needs it for the descriptions of clips."),
      t("The … button has more options, such as saving only the CSV or removing metadata."),
    ],
  },
];

export function Guide({ onLanguage, onClose }: { onLanguage: (language: Language) => void; onClose: () => void }) {
  const dialog = useModal();
  const [page, setPage] = useState(0);
  const last = page === PAGES.length - 1;

  return (
    <dialog ref={dialog} className="guide" onClose={onClose}>
      <p className="hint">{t("{n} of {total}", { n: page + 1, total: PAGES.length })}</p>
      <h2>{PAGES[page].title}</h2>
      {PAGES[page].text.map((text) => <p key={text}>{text}</p>)}
      {page === 0 && (
        <fieldset className="segments" aria-label={t("Language")}>
          {LANGUAGES.map(([id, name]) => (
            <label key={id}>
              <input type="radio" name="language" checked={language === id} onChange={() => onLanguage(id)} /> {name}
            </label>
          ))}
        </fieldset>
      )}
      <div className="actions">
        {!last && <button className="quiet" onClick={onClose}>{t("Skip")}</button>}
        {page > 0 && <button onClick={() => setPage(page - 1)}>{t("Back")}</button>}
        <button data-first className="primary" onClick={() => (last ? onClose() : setPage(page + 1))}>{last ? t("Got it") : t("Next")}</button>
      </div>
    </dialog>
  );
}
