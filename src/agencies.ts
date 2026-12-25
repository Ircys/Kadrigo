import type { Info, Kind } from "./api";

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
  notes: string[];
};

const RATES = [23.976, 24, 25, 29.97, 30, 50, 59.94, 60];
const MORE_RATES = [...RATES, 47.95, 48];
const HD: [number, number] = [1280, 720];
const FULL_HD: [number, number] = [1920, 1080];

const UNSURE = "The agency does not publish a description of its CSV file. This one follows descriptions by other contributors, so try it with one file first.";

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
      "Names of files can have up to 30 characters.",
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
      "Clips arrive without texts there. Upload the CSV after them, then refresh the page.",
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
      "Its technical rules are visible only after signing in, so Kadrigo cannot check them.",
      "Keywords come from its own dictionary. After the upload it asks about those it does not know.",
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
      "Asks for clips without sound, unless the sound matters.",
      "Asks for names without spaces, dashes and accents.",
    ],
  },
  {
    id: "depositphotos",
    name: "Depositphotos",
    photo: { pixels: [3.8], megabytes: 50 },
    clip: { seconds: [3, 60], gigabytes: 4, least: [320, 240], rates: RATES },
    keywords: [8, 50],
    csv: "depositphotos.csv",
    notes: ["Does not take pictures made by AI.", UNSURE],
  },
  {
    id: "123rf",
    name: "123RF",
    photo: { pixels: [6], megabytes: 30 },
    clip: { seconds: [0, 120], gigabytes: 4, least: HD },
    keywords: [7],
    csv: "123rf.csv",
    notes: ["Keywords have to be in English.", "Descriptions over 180 characters may be cut.", UNSURE],
  },
  {
    id: "dreamstime",
    name: "Dreamstime",
    photo: { pixels: [3, 70] },
    keywords: [7, 50],
    notes: ["Categories have to be picked on its page.", "Its rules for clips are out of date, so Kadrigo does not check them."],
  },
  {
    id: "vecteezy",
    name: "Vecteezy",
    photo: { pixels: [4], megabytes: 50, png: 25 },
    clip: { seconds: [5, 120], gigabytes: 4, least: FULL_HD, rates: MORE_RATES, hevc: false },
    keywords: [5, 50],
    csv: "vecteezy.csv",
    notes: [
      "Asks for titles of 3 to 8 words, different for every file.",
      "The first 5 keywords weigh the most.",
      "Whether a file is free or paid comes from the upload settings on its page.",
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
    notes: ["Upload the files, add the CSV, then submit them for review.", "Its rules say nothing about editorial files."],
  },
  {
    id: "alamy",
    name: "Alamy",
    photo: { pixels: [6] },
    keywords: [5, 50],
    notes: ["Takes clips only from other agencies.", "Refuses photos from phones released before 2020."],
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
export function namesOf(list: Agency[], word = "and") {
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
    below(pixels, (a) => a.photo.pixels?.[0], (names, limit) => `Too small for ${names}: ${pixels.toFixed(1)} MP, at least ${limit} MP needed`);
    above(pixels, (a) => a.photo.pixels?.[1], (names, limit) => `Too large for ${names}: ${pixels.toFixed(0)} MP, up to ${limit} MP allowed`);
    below(brief, (a) => a.photo.side?.[0], (names, limit) => `Too small for ${names}: ${width} × ${height}, at least ${limit} pixels on each side needed`);
    above(long, (a) => a.photo.side?.[1], (names, limit) => `Too large for ${names}: ${width} × ${height}, up to ${limit} pixels on each side allowed`);
    if (fixed) return found;
    if (info.transparent) {
      const without = all.filter((agency) => !agency.photo.png);
      if (without.length) found.push(`PNG with an empty background does not go to ${namesOf(without, "or")}`);
      above(pixels, (a) => (a.photo.pixels?.[1] ? undefined : a.photo.png), (names, limit) => `Too large for a PNG at ${names}: ${pixels.toFixed(0)} MP, up to ${limit} MP allowed`);
      above(size / MB, (a) => a.photo.png && a.photo.megabytes, (names, limit) => `Too big for ${names}: ${(size / MB).toFixed(0)} MB, up to ${limit} MB allowed`);
      if (profile && !sRGB(profile)) found.push(`Agencies want sRGB colors, this picture uses ${profile}`);
      return found;
    }
    const jpegOnly = all.filter((agency) => !agency.photo.tiff);
    if (/\.tiff?$/i.test(name)) {
      if (jpegOnly.length) found.push(`Only JPEG photos go to ${namesOf(jpegOnly)}`);
    } else above(size / MB, (a) => a.photo.megabytes, (names, limit) => `Too big for ${names}: ${(size / MB).toFixed(0)} MB, up to ${limit} MB allowed`);
    if (profile && !sRGB(profile)) found.push(`Agencies want sRGB colors, this photo uses ${profile}`);
    return found;
  }
  below(duration, (a) => a.clip?.seconds[0], (names, limit) => `Too short for ${names}: ${duration.toFixed(1)} s, at least ${limit} s needed`);
  // Containers round the length up by a frame or two.
  above(duration - 0.1, (a) => a.clip?.seconds[1], (names, limit) => `Too long for ${names}: ${duration.toFixed(1)} s, up to ${limit} s allowed`);
  const small = all.filter(({ clip }) => clip?.least && (long < clip.least[0] || brief < clip.least[1]) && !(clip.least === FULL_HD && (brief >= 1080 || long >= 1920)));
  if (small.length) {
    const [w, h] = small.map((agency) => agency.clip!.least!).reduce((a, b) => (a[0] > b[0] ? a : b));
    found.push(`Too small for ${namesOf(small)}: ${width} × ${height}, at least ${w} × ${h} needed`);
  }
  const off = all.filter(({ clip }) => fps && clip?.rates && !clip.rates.some((rate) => Math.abs(rate - fps) < (fixed ? fps * 0.005 : 0.02)));
  if (off.length) found.push(`${Number(fps.toFixed(2))} fps is not on the list of ${namesOf(off)}`);
  if (fixed) return found;
  const strict = all.filter(({ clip }) => clip?.hevc === false);
  if (/^(hvc1|hev1|dvh)/.test(codec) && strict.length) found.push(`H.265 is not on the list of ${namesOf(strict)}. H.264 is safer`);
  above(size / 1e9, (a) => a.clip?.gigabytes, (names, limit) => `Too big for ${names}: up to ${limit} GB allowed`);
  return found;
}

const between = ([least, most]: Range, unit: string) =>
  most === undefined ? `at least ${least}${unit}` : least ? `${least} to ${most}${unit}` : `up to ${most}${unit}`;

/** The rules in words, for the list of agencies. */
export function rulesOf({ photo, clip, keywords, csv }: Agency): [string, string][] {
  const photos = [
    photo.tiff ? "JPEG or TIFF" : photo.png ? "JPEG, or PNG with an empty background" : "JPEG",
    ...(photo.pixels ? [between(photo.pixels, " MP")] : []),
    ...(photo.side ? [`${between(photo.side, "")} pixels on each side`] : []),
    ...(photo.megabytes ? [`up to ${photo.megabytes} MB`] : []),
  ];
  const clips = clip && [
    between(clip.seconds, " s"),
    ...(clip.least ? [`at least ${clip.least.join(" × ")}`] : []),
    ...(clip.gigabytes ? [`up to ${clip.gigabytes} GB`] : []),
    ...(clip.rates ? [clip.rates.map((rate) => Number(rate.toFixed(2))).sort((a, b) => a - b).join(", ").concat(" fps")] : []),
  ];
  return [
    ["Photos", photos.join(", ")],
    ...(clips ? [["Clips", clips.join(", ")] as [string, string]] : []),
    ["Keywords", between(keywords, "")],
    ["Texts", csv ? `Inside the files and in ${csv}` : "Inside the files. It takes no CSV"],
  ];
}
