import type { Info, Kind } from "./api";
import { language, number, t, type Text } from "./language";

/** The CSV files are in crates/core/src/agency.rs. */
export type AgencyId = "adobe" | "shutterstock" | "istock" | "pond5" | "depositphotos" | "123rf" | "dreamstime" | "vecteezy" | "magnific" | "alamy";

/** Numbers that a file has to fit between. The second one can be missing. */
type Range = [number, number?];
export type Agency = {
  id: AgencyId;
  name: string;
  photo: {
    /** Megapixels. */
    pixels?: Range;
    /** Pixels on each side. */
    side?: Range;
    megabytes?: number;
    /** Takes TIFF too. */
    tiff?: boolean;
    /** Takes PNG files with an empty background, up to this many megapixels. */
    png?: number;
  };
  /** Missing when the agency takes no clips, or does not publish its rules. */
  clip?: {
    seconds: Range;
    gigabytes?: number;
    /** The longer and the shorter side. */
    least?: [number, number];
    rates?: number[];
    /** Whether H.265 is on its list. */
    hevc?: boolean;
  };
  /** The fewest and the most of them. */
  keywords: Range;
  csv?: string;
  notes: Text[];
};

const RATES = [23.976, 24, 25, 29.97, 30, 50, 59.94, 60];
const MORE_RATES = [...RATES, 47.95, 48];
const HD: [number, number] = [1280, 720];
const FULL_HD: [number, number] = [1920, 1080];

const UNSURE = "The agency does not describe its CSV format. This one is based on advice from other contributors, so try it with one file first.";

/** From the pages of the agencies, December 2026. */
export const AGENCIES: Agency[] = [
  {
    id: "adobe",
    name: "Adobe Stock",
    photo: { pixels: [4, 100], megabytes: 45, png: 100 },
    clip: { seconds: [5, 60], gigabytes: 3.9, least: FULL_HD, rates: RATES, hevc: false },
    keywords: [1, 49],
    csv: "adobe-stock.csv",
    notes: [
      "The first 10 keywords weigh the most.",
      "Editorial files can show brands and places, but no recognizable people.",
      "File names can have up to 30 characters.",
    ],
  },
  {
    id: "shutterstock",
    name: "Shutterstock",
    photo: { pixels: [4], megabytes: 50 },
    clip: { seconds: [5, 60], gigabytes: 10, least: [640, 480], rates: [...RATES, 48], hevc: false },
    keywords: [7, 50],
    csv: "shutterstock.csv",
    notes: [
      "Shutterstock does not read descriptions from clips. Upload the CSV after them, then refresh the page.",
      "The description needs at least 5 words. There is no title.",
      "Editorial descriptions start with the city, country and date. Kadrigo adds them.",
      "Editorial files cannot be retouched.",
    ],
  },
  {
    id: "istock",
    name: "iStock (Getty Images)",
    photo: {},
    keywords: [5, 50],
    csv: "istock.csv",
    notes: [
      "The technical requirements are visible only after signing in, so Kadrigo does not check them.",
      "Keywords come from a fixed dictionary. After the upload you will be asked about unknown ones.",
      UNSURE,
    ],
  },
  {
    id: "pond5",
    name: "Pond5",
    photo: { pixels: [2, 170], side: [1200], tiff: true },
    clip: { seconds: [5, 60], gigabytes: 5, least: [640, 480], rates: MORE_RATES, hevc: true },
    keywords: [10, 50],
    csv: "pond5.csv",
    notes: [
      "Upload the files first, then the CSV on the Apply CSV page.",
      "Clips in HD can have up to 3 GB.",
      "Clips from phones and drones need at least 1080p.",
      "Prefers clips without sound, unless the sound matters.",
      "File names should have no spaces, dashes or accents.",
    ],
  },
  {
    id: "depositphotos",
    name: "Depositphotos",
    photo: { pixels: [3.8], megabytes: 50 },
    clip: { seconds: [3, 60], gigabytes: 4, least: [320, 240], rates: RATES },
    keywords: [8, 50],
    csv: "depositphotos.csv",
    notes: ["Does not accept AI-generated images.", UNSURE],
  },
  {
    id: "123rf",
    name: "123RF",
    photo: { pixels: [6], megabytes: 30 },
    clip: { seconds: [0, 120], gigabytes: 4, least: HD },
    keywords: [7],
    csv: "123rf.csv",
    notes: ["Keywords must be in English.", "Descriptions over 180 characters may be cut.", UNSURE],
  },
  {
    id: "dreamstime",
    name: "Dreamstime",
    photo: { pixels: [3, 70] },
    keywords: [7, 50],
    notes: ["Categories are chosen on the website.", "The published requirements for clips are out of date, so Kadrigo does not check them."],
  },
  {
    id: "vecteezy",
    name: "Vecteezy",
    photo: { pixels: [4], megabytes: 50, png: 25 },
    clip: { seconds: [5, 120], gigabytes: 4, least: FULL_HD, rates: MORE_RATES, hevc: false },
    keywords: [5, 50],
    csv: "vecteezy.csv",
    notes: [
      "Titles should have 3 to 8 words and be different for every file.",
      "The first 5 keywords weigh the most.",
      "You choose between free and paid files in the upload settings on the website.",
      UNSURE,
    ],
  },
  {
    id: "magnific",
    name: "Magnific (Freepik)",
    photo: { side: [2000, 10000], megabytes: 80 },
    clip: { seconds: [2, 120], gigabytes: 5, least: HD },
    keywords: [5, 50],
    csv: "magnific.csv",
    notes: ["Upload the files, add the CSV, then submit them for review.", "The requirements do not mention editorial files."],
  },
  {
    id: "alamy",
    name: "Alamy",
    photo: { pixels: [6] },
    keywords: [5, 50],
    notes: ["Accepts clips only from other agencies.", "Does not accept photos from phones released before 2020."],
  },
];

const STORED = "agencies";
export function chosenAgencies(): AgencyId[] {
  try {
    const list: unknown = JSON.parse(localStorage.getItem(STORED) ?? "");
    if (Array.isArray(list)) return AGENCIES.map((agency) => agency.id).filter((id) => list.includes(id));
  } catch {
    // Nothing was chosen yet.
  }
  return ["adobe", "shutterstock"];
}
export const rememberAgencies = (ids: AgencyId[]) => localStorage.setItem(STORED, JSON.stringify(ids));

const known = new Map(AGENCIES.map((agency) => [agency.id, agency]));
export const agenciesOf = (ids: AgencyId[]) => ids.map((id) => known.get(id)!);

/** `Adobe Stock, Pond5 and Alamy`. */
export function namesOf(list: Agency[], word = t("and")) {
  const names = list.map((agency) => agency.name.replace(/ \(.*/, ""));
  return names.length > 1 ? `${names.slice(0, -1).join(", ")} ${word} ${names[names.length - 1]}` : (names[0] ?? "");
}

const MB = 1e6;
const sRGB = (profile: string) => /srgb/i.test(profile) && !/p3/i.test(profile);

/**
 * What would get the file rejected before anyone looks at it.
 * `fixed`: the copy will be converted, see crates/core/src/convert.rs.
 */
export function agencyLimits(ids: AgencyId[], info: Info, kind: Kind, size: number, name: string, fixed: boolean): string[] {
  const { width, height, duration, fps, codec, profile } = info;
  const all = agenciesOf(ids);
  const found: string[] = [];
  /** One line for all the agencies that refuse the file, with a limit good for each of them. */
  function below(value: number, limitOf: (agency: Agency) => number | undefined, say: (names: string, limit: number) => string) {
    const against = all.filter((agency) => value < (limitOf(agency) ?? 0));
    if (against.length) found.push(say(namesOf(against), Math.max(...against.map((agency) => limitOf(agency)!))));
  }
  function above(value: number, limitOf: (agency: Agency) => number | undefined, say: (names: string, limit: number) => string) {
    const against = all.filter((agency) => value > (limitOf(agency) ?? Infinity));
    if (against.length) found.push(say(namesOf(against), Math.min(...against.map((agency) => limitOf(agency)!))));
  }
  const [long, brief] = [Math.max(width, height), Math.min(width, height)];
  if (kind === "photo") {
    const pixels = (width * height) / 1e6;
    const heavy = () => above(size / MB, (a) => a.photo.megabytes, (names, limit) => t("Too big for {names}: {now}, limit {limit}", { names, now: `${number(size / MB, 0)} MB`, limit: `${limit} MB` }));
    below(pixels, (a) => a.photo.pixels?.[0], (names, limit) => t("Too small for {names}: {now}, minimum {limit}", { names, now: `${number(pixels)} MP`, limit: `${number(limit)} MP` }));
    above(pixels, (a) => a.photo.pixels?.[1], (names, limit) => t("Too large for {names}: {now}, maximum {limit}", { names, now: `${number(pixels, 0)} MP`, limit: `${limit} MP` }));
    below(brief, (a) => a.photo.side?.[0], (names, limit) => t("Too small for {names}: {now}, minimum {limit} pixels on each side", { names, now: `${width} × ${height}`, limit }));
    above(long, (a) => a.photo.side?.[1], (names, limit) => t("Too large for {names}: {now}, maximum {limit} pixels on each side", { names, now: `${width} × ${height}`, limit }));
    if (fixed) return found;
    if (info.transparent) {
      const without = all.filter((agency) => !agency.photo.png);
      if (without.length) found.push(t("A PNG with an empty background is not accepted by {names}", { names: namesOf(without, t("or")) }));
      above(pixels, (a) => (a.photo.pixels?.[1] ? undefined : a.photo.png), (names, limit) => t("PNG too large for {names}: {now}, maximum {limit}", { names, now: `${number(pixels, 0)} MP`, limit: `${limit} MP` }));
      above(size / MB, (a) => a.photo.png && a.photo.megabytes, (names, limit) => t("Too big for {names}: {now}, limit {limit}", { names, now: `${number(size / MB, 0)} MB`, limit: `${limit} MB` }));
    } else {
      const jpegOnly = all.filter((agency) => !agency.photo.tiff);
      if (!/\.tiff?$/i.test(name)) heavy();
      else if (jpegOnly.length) found.push(t("{names}: only JPEG photos are accepted", { names: namesOf(jpegOnly) }));
    }
    if (profile && !sRGB(profile)) found.push(t("Agencies need sRGB colors, and this file uses {profile}", { profile }));
    return found;
  }
  const seconds = `${number(duration, 1, 1)} s`;
  below(duration, (a) => a.clip?.seconds[0], (names, limit) => t("Too short for {names}: {now}, minimum {limit}", { names, now: seconds, limit: `${limit} s` }));
  // Containers round the length up by a frame or two.
  above(duration - 0.1, (a) => a.clip?.seconds[1], (names, limit) => t("Too long for {names}: {now}, maximum {limit}", { names, now: seconds, limit: `${limit} s` }));
  const small = all.filter(({ clip }) => clip?.least && (long < clip.least[0] || brief < clip.least[1]) && !(clip.least === FULL_HD && (brief >= 1080 || long >= 1920)));
  if (small.length) {
    const [w, h] = small.map((agency) => agency.clip!.least!).reduce((a, b) => (a[0] > b[0] ? a : b));
    found.push(t("Too small for {names}: {now}, minimum {limit}", { names: namesOf(small), now: `${width} × ${height}`, limit: `${w} × ${h}` }));
  }
  const off = all.filter(({ clip }) => fps && clip?.rates && !clip.rates.some((rate) => Math.abs(rate - fps) < (fixed ? fps * 0.005 : 0.02)));
  if (off.length) found.push(t("{names}: {fps} fps is not on the list of accepted frame rates", { names: namesOf(off), fps: number(fps, 2) }));
  if (fixed) return found;
  const strict = all.filter(({ clip }) => clip?.hevc === false);
  if (/^(hvc1|hev1|dvh)/.test(codec) && strict.length) found.push(t("{names}: H.265 is not on the list of accepted formats, H.264 is safer", { names: namesOf(strict) }));
  above(size / 1e9, (a) => a.clip?.gigabytes, (names, limit) => t("Too big for {names}: {now}, limit {limit}", { names, now: `${number(size / 1e9)} GB`, limit: `${number(limit)} GB` }));
  return found;
}

const between = ([least, most]: Range, unit: string) => {
  const [from, to] = [`${number(least)}${unit}`, `${number(most ?? 0)}${unit}`];
  if (most === undefined) return t("at least {least}", { least: from });
  return least ? t("{least} to {most}", { least: number(least), most: to }) : t("up to {most}", { most: to });
};

/** The rules in words, for the list of agencies. */
export function rulesOf({ photo, clip, keywords, csv }: Agency): [string, string][] {
  const photos = [
    photo.tiff ? t("JPEG or TIFF") : photo.png ? t("JPEG, or PNG with an empty background") : "JPEG",
    ...(photo.pixels ? [between(photo.pixels, " MP")] : []),
    ...(photo.side ? [t("{range} pixels on each side", { range: between(photo.side, "") })] : []),
    ...(photo.megabytes ? [between([0, photo.megabytes], " MB")] : []),
  ];
  const clips = clip && [
    between(clip.seconds, " s"),
    ...(clip.least ? [t("at least {least}", { least: clip.least.join(" × ") })] : []),
    ...(clip.gigabytes ? [between([0, clip.gigabytes], " GB")] : []),
    ...(clip.rates ? [`${[...clip.rates].sort((a, b) => a - b).map((rate) => number(rate, 2)).join(language === "pl" ? "; " : ", ")} fps`] : []),
  ];
  return [
    [t("Photos"), photos.join(", ")],
    ...(clips ? [[t("Clips"), clips.join(", ")] as [string, string]] : []),
    [t("Keywords"), between(keywords, "")],
    [t("Descriptions"), csv ? t("read from the files and from {name}", { name: csv }) : t("read from the files, without a CSV")],
  ];
}
