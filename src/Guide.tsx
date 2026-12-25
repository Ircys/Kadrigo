import { useState } from "react";
import { useModal } from "./modal";
import { THANKS } from "./thanks";

const PAGES = [
  {
    title: "Welcome to Kadrigo",
    text: [THANKS, "The next pages show how to go from a folder of photos and clips to files ready for the agencies."],
  },
  {
    title: "Choose your agencies",
    text: ["Click Agencies and tick the ones you sell on. The app then checks your files against their rules and prepares their CSV files. The same window shows what each agency wants."],
  },
  {
    title: "Pick a folder",
    text: ["Choose the folder with your photos (JPG, PNG, HEIC, TIFF and more) and clips (MP4, MOV, MKV, AVI and more). Subfolders are included.", "The folder stays in the side bar with everything you have done, also when it is not saved to files yet. The cross next to it takes it off the list."],
  },
  {
    title: "Describe your files",
    text: [
      "With AI: click Set up AI and choose between Claude, Gemini and OpenAI, each with your own API key, or a free model on this computer. Then click Describe. A note such as the place makes the results more accurate. You can write one for the whole folder and one for each file. A monthly spending limit can be set in the same window.",
      "By hand: click Write myself and fill in the fields. It costs nothing and needs no key.",
    ],
  },
  {
    title: "Commercial or editorial",
    text: [
      "Commercial is for shots with no visible brands, and with a release for any recognizable person. The AI points out the brands, texts and people it sees, but it can miss some. Check for brands takes a closer look.",
      "Editorial is for news, events, brands and people without a release. Add the city, country and date, and the app puts them in front of the description the way Shutterstock wants.",
      "Adobe Stock takes only illustrative editorial, without recognizable people.",
    ],
  },
  {
    title: "Check the text",
    text: [
      "Fix anything you like. The counters show limits that fit every agency: 70 characters for a title, 200 for a description, 49 keywords.",
      "Put the most important keywords first. Adobe Stock gives the first 10 the most weight.",
      "To add or remove a word in all files, open Whole folder on the right. Page Up and Page Down go to the previous and next file.",
      "Right-click a file for more tools. Trim cuts out a part of a clip, steadies or straightens it, slows down one shot at 48 fps or more, or saves a frame as a photo. Retouch removes or blurs a logo, cleans dust spots, and crops or straightens a photo. Both save a new file, and the original stays.",
      "Leave out skips a file.",
    ],
  },
  {
    title: "Save",
    text: [
      "Tagged copies go to a new folder next to the old one, with “- tagged” in its name. The originals are not touched.",
      "Photos and clips in formats that agencies refuse are converted on the way, for example HEIC to JPG or MKV to MP4. A PNG with an empty background stays a PNG. The panel on the right shows what the copy will be.",
      "The same folder gets a CSV file for each chosen agency that takes one. Agencies read the texts from the files. Upload the CSV too, after the files, for the categories and for clips at Shutterstock, which come up empty without it.",
      "Need only the texts? Click … at the bottom, then Save only the CSV. The files go next to the originals and no copies are made.",
      "Remove metadata, in the menu of a file, makes a clean copy without texts, camera, date and place. The … menu does it for all files. These copies go to a folder with “- clean” in its name.",
      "History keeps every text you made, with a Copy button.",
    ],
  },
];

export function Guide({ onClose }: { onClose: () => void }) {
  const dialog = useModal();
  const [page, setPage] = useState(0);
  const last = page === PAGES.length - 1;

  return (
    <dialog ref={dialog} className="guide" onClose={onClose}>
      <p className="hint">Step {page + 1} of {PAGES.length}</p>
      <h2>{PAGES[page].title}</h2>
      {PAGES[page].text.map((text) => <p key={text}>{text}</p>)}
      <div className="actions">
        {!last && <button className="quiet" onClick={onClose}>Skip</button>}
        {page > 0 && <button onClick={() => setPage(page - 1)}>Back</button>}
        <button data-first className="primary" onClick={() => (last ? onClose() : setPage(page + 1))}>{last ? "Got it" : "Next"}</button>
      </div>
    </dialog>
  );
}
