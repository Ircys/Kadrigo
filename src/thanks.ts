import { t } from "./language";
import { read } from "./stored";

/** The app asks for support after this many saved files, and then after every thousand. */
const FIRST = [100, 500];

/** Adds to the number of files saved so far. Returns the round number that it has just passed, if any. */
export function countSaved(more: number): number {
  const before = read("saved", 0);
  const now = before + more;
  localStorage.setItem("saved", String(now));
  const passed = [...FIRST, Math.floor(now / 1000) * 1000].filter((mark) => before < mark && mark <= now);
  return Math.max(0, ...passed);
}

/** For new users and after each update. */
export const THANKS = t("Thank you for downloading Kadrigo and helping to test the alpha version. If something does not work or you miss a feature, let us know through Feedback.");
