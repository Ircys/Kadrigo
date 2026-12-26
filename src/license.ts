export type License = "commercial" | "editorial";
/** Place and date of an editorial file. The date is written as YYYY-MM-DD. */
export type Place = { city: string; country: string; date: string };

export const NOWHERE: Place = { city: "", country: "", date: "" };

const tidy = (text: string) => text.trim().replace(/\s+/g, " ");

/** Fields filled in for one file come first, then the shared ones, then the date stored in the file. */
export const mergePlace = (own: Place, shared: Place, fileDate = ""): Place => ({
  city: tidy(own.city) || tidy(shared.city),
  country: tidy(own.country) || tidy(shared.country),
  date: own.date || shared.date || fileDate,
});

export const missingPlace = (place: Place) => (["city", "country", "date"] as const).filter((name) => !place[name]);

/** The opening that Shutterstock requires in editorial descriptions: `CITY, COUNTRY – MONTH DAY, YEAR: `. */
export function dateline(place: Place) {
  if (missingPlace(place).length) return "";
  const [year, month, day] = place.date.split("-").map(Number);
  const name = new Date(Date.UTC(year, month - 1, day)).toLocaleString("en-US", { month: "long", timeZone: "UTC" });
  return `${place.city}, ${place.country} – ${name} ${day}, ${year}: `.toUpperCase();
}
