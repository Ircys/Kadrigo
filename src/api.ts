import type { AgencyId } from "./agencies";
import { Channel, invoke } from "@tauri-apps/api/core";
import { getCurrentWebview, type DragDropEvent } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open } from "@tauri-apps/plugin-dialog";
import type { Language } from "./language";
import type { License } from "./license";
import type { Chosen, Maker } from "./makers";

export type Kind = "photo" | "video";
export type Quality = "fast" | "precise";
export type Meta = { title: string; description: string; keywords: string[] };
export type Info = { width: number; height: number; duration: number; fps: number; date: string | null; codec: string; transparent?: boolean; sound?: boolean; blurred?: boolean; damaged?: boolean; profile: string; texts?: Meta | null; fix?: Fix | null; /** Set by the check before upload. */ problems?: Problem[] | null };
export type Fault = "shaky" | "noisy" | "dark" | "burnt" | "tilted" | "flickering" | "blackStart" | "blackEnd";
/** `amount`: degrees, seconds or strength, as in crates/core/src/check.rs. */
export type Problem = { fault: Fault; amount: number };
/** What agencies need the copy converted to. `must`: they never take the original format. */
export type Fix = { label: string; must: boolean };
/** `adobe` is a category number, counted from 1. `shutterstock` holds up to two names. */
export type Picked = { adobe: number | null; shutterstock: string[] };
/** The outcome of a closer look for brands. `clean` is the longest part of a clip without them, in seconds. */
export type Check = { clean: [number, number] | null };
/** `brands` lists logos and texts that the AI noticed. `person`: somebody can be recognized. `origin` is the name of the clip this one was cut out of. */
export type Entry = Meta & Picked & { brands: string[]; person: boolean; check: Check | null; origin: string; dateline: string; license: License; city: string; country: string; date: string };
export type PastEntry = Entry & { id: number; name: string; updated: number; saved: string | null };
export type ScanItem = { id: number; name: string; kind: Kind; size: number; short: string | null; remade: string | null; past?: PastEntry | null; seen?: Seen | null };
/** `whole` is false as long as a clip has only its first picture. */
export type Seen = { info: Info; thumb: string; whole: boolean };
/** Options for all copies in the folder. */
export type Saving = { short: boolean; silent: boolean; convert: boolean };
/** Seconds where a clip can start and end. */
export type Cuts = { frames: number[]; starts: number[]; ends: number[] };
export type Rect = { x: number; y: number; width: number; height: number };
export type Effect = "remove" | "blur";
/** A marked place, in pixels of the photo. */
export type Area = { shape: "brush"; points: [number, number][]; radius: number } | ({ shape: "box" } & Rect);
/** Where a marked place is in a clip. Each move turns a point of the marked frame into a point of the frame number `first`, `first + 1` and so on. */
export type Followed = { first: number; moves: [number, number, number, number, number, number][] };
export type Categories = { adobe: string[]; photo: string[]; video: string[] };
/** `cost`: an answer that cannot be used is paid for too. */
export type AiError = { message: string; fatal: boolean; cost?: number };

export type Spot = { x: number; y: number; radius: number };

/** A photo in the retouch window after a change. One pixel on the screen is a square of `step` pixels, and `part` has to
 * be drawn again. `turns` says how many of the `changes` turned the photo, and `degrees` by how much the last one did. */
export type Shown = { width: number; height: number; step: number; part: Rect; changes: number; turns: number; degrees: number };

/** `degrees` go clockwise, and `slower` says how many times longer each frame is shown. */
export type Changes = { steady: boolean; degrees: number; slower: number };

type OnProgress = (part: number) => void;
function channel(onProgress: OnProgress) {
  const progress = new Channel<number>();
  progress.onmessage = onProgress;
  return progress;
}

export const api = {
  scan: (source: string, output: string) => invoke<ScanItem[]>("scan_folder", { source, output }),
  /** Files that came to the open folder since the last call. */
  newFiles: (source: string, output: string) => invoke<ScanItem[]>("new_files", { source, output }),
  /** Photos and clips of types that the app does not open, such as `{ HEIC: 3 }`. */
  others: (source: string, output: string) => invoke<Record<string, number>>("other_files", { source, output }),
  preview: (id: number) => invoke<Seen>("make_preview", { id }),
  finishPreview: (id: number) => invoke<Seen>("finish_preview", { id }),
  /** A picture large enough to judge the focus. */
  closeup: (id: number) => invoke<string>("closeup", { id }),
  frames: (id: number) => invoke<{ at: number; url: string }[]>("frames", { id }),
  cuts: (id: number) => invoke<Cuts>("cuts", { id }),
  playable: (id: number) => invoke<ArrayBuffer>("playable", { id }),
  trim: (id: number, start: number, end: number, changes: Changes, output: string, onProgress: OnProgress) =>
    invoke<ScanItem>("trim_clip", { id, start, end, changes, output, progress: channel(onProgress) }),
  saveFrame: (id: number, at: number, degrees: number, output: string) => invoke<ScanItem>("save_frame", { id, at, degrees, output }),
  retouch: {
    open: (id: number) => invoke<Shown>("retouch_open", { id }),
    view: (id: number, part: Rect | null) => invoke<ArrayBuffer>("retouch_view", { id, part }),
    apply: (id: number, effect: Effect, area: Area) => invoke<Shown>("retouch_apply", { id, effect, area }),
    dust: (id: number) => invoke<Spot[]>("retouch_dust", { id }),
    clean: (id: number, spots: Spot[]) => invoke<Shown>("retouch_clean", { id, spots }),
    straighten: (id: number, degrees: number) => invoke<Shown>("retouch_straighten", { id, degrees }),
    undo: (id: number) => invoke<Shown>("retouch_undo", { id }),
    save: (id: number, crop: Rect | null, output: string) => invoke<ScanItem>("retouch_save", { id, crop, output }),
    close: (id: number) => invoke<void>("retouch_close", { id }),
  },
  clip: {
    open: (id: number) => invoke<{ width: number; height: number; frames: number[] }>("clip_open", { id }),
    mark: (id: number, effect: Effect, frame: number, place: Rect, onProgress: OnProgress) =>
      invoke<Followed>("clip_mark", { id, effect, frame, place, progress: channel(onProgress) }),
    dust: (id: number, onProgress: OnProgress) => invoke<Spot[]>("clip_dust", { id, progress: channel(onProgress) }),
    clean: (id: number, spots: Spot[], onProgress: OnProgress) =>
      invoke<void>("clip_clean", { id, spots, progress: channel(onProgress) }),
    stop: () => invoke<void>("clip_stop"),
    unmark: (id: number, index: number) => invoke<void>("clip_unmark", { id, index }),
    draft: (id: number) => invoke<ArrayBuffer>("clip_draft", { id }),
    save: (id: number, output: string, onProgress: OnProgress) =>
      invoke<ScanItem>("clip_save", { id, output, progress: channel(onProgress) }),
    close: (id: number) => invoke<void>("clip_close", { id }),
  },
  describe: (id: number, chosen: Chosen, quality: Quality, note: string, about: string, editorial: { dateline: string } | null, many: boolean) =>
    invoke<{ meta: Meta; brands: string[]; person: boolean; cost: number } & Picked>("describe", { id, chosen, quality, note, about, editorial, many }),
  checkBrands: (id: number, chosen: Chosen, quality: Quality) => invoke<{ brands: string[]; check: Check; cost: number }>("check_brands", { id, chosen, quality }),
  /** Looks for shake, noise and other problems on this computer, without AI. */
  check: (id: number, onProgress: OnProgress) => invoke<Problem[]>("check_file", { id, progress: channel(onProgress) }),
  accept: (id: number) => invoke<Problem[]>("accept_file", { id }),
  repair: (id: number, problems: Problem[], output: string, onProgress: OnProgress) => invoke<ScanItem>("repair_file", { id, problems, output, progress: channel(onProgress) }),
  /** Goes before a batch of checks or repairs, so that an earlier stop does not end it. */
  begin: () => invoke<void>("begin"),
  prepareSave: (ids: number[], output: string, saving?: Saving) => invoke<number[]>("prepare_save", { ids, output, saving }),
  save: (id: number, output: string, saving: Saving, entry: Entry) => invoke<Entry>("save_file", { id, output, saving, entry }),
  remember: (id: number, entry: Entry) => invoke<void>("remember", { id, entry }),
  writeCsv: (output: string, agencies: AgencyId[]) => invoke<void>("write_csv", { output, agencies }),
  /** The CSV files alone, next to the originals. */
  writeCsvOnly: (texts: [number, Entry][], agencies: AgencyId[]) => invoke<void>("write_csv_only", { texts, agencies }),
  /** A copy without any metadata. */
  clean: (id: number, output: string) => invoke<void>("clean_file", { id, output }),
  history: (search: string, kind: Kind | null, limit: number, offset: number) =>
    invoke<(PastEntry & { thumb: string; kind: Kind; folder: string })[]>("history", { search, kind, limit, offset }),
  historyCounts: (search: string) => invoke<{ photo: number; video: number }>("history_counts", { search }),
  deletePast: (ids: number[]) => invoke<void>("delete_past", { ids }),
  clearHistory: () => invoke<void>("clear_history"),
  folders: () => invoke<{ path: string; data: string; shown: boolean }[]>("folders"),
  keepFolder: (path: string, data: string, shown: boolean) => invoke<void>("keep_folder", { folder: { path, data, shown } }),
  copy: (text: string) => invoke<void>("copy_text", { text }),
  categories: () => invoke<Categories>("categories"),
  hasKey: (maker: Maker) => invoke<boolean>("has_key", { maker }),
  saveKey: (maker: Maker, key: string) => invoke<void>("save_key", { maker, key }),
  deleteKey: (maker: Maker) => invoke<void>("delete_key", { maker }),
  localModels: () => invoke<string[]>("local_models"),
  /** Null when this version is the latest. `ready` means that the app can install the newer one on its own. */
  checkUpdate: () => invoke<{ version: string; ready: boolean } | null>("check_update"),
  downloadUpdate: (onProgress: (part: number) => void) => {
    const progress = new Channel<number>();
    progress.onmessage = onProgress;
    return invoke<void>("download_update", { progress });
  },
  /** Closes the app and opens the new version. */
  installUpdate: () => invoke<void>("install_update"),
  openPage: (page: { keys: Maker } | { upload: AgencyId } | { rules: AgencyId } | { donate: Language } | "download" | "feedback") => invoke<void>("open_page", { page }),
  openFolder: (path: string) => invoke<void>("open_folder", { path }),
  onDrag: (act: (drag: DragDropEvent) => void) => getCurrentWebview().onDragDropEvent((event) => act(event.payload)),
  /** `allow` decides if the window can close now. */
  onClose: (allow: () => Promise<boolean>) =>
    getCurrentWindow().onCloseRequested(async (event) => {
      if (!(await allow())) event.preventDefault();
    }),
  close: () => getCurrentWindow().destroy(),
  /** The same path for a folder, and the folder with it for a file. */
  folderOf: (path: string) => invoke<string>("folder_of", { path }),
  pickFolder: (title: string, defaultPath?: string) =>
    open({ directory: true, title, defaultPath: defaultPath || undefined }),
};

/** Runs tasks a few at a time; `stop` ends the run before the next task. */
export async function pool<T>(items: T[], size: number, work: (item: T) => Promise<void>, stop: () => boolean) {
  const queue = [...items];
  const worker = async () => {
    while (queue.length > 0 && !stop()) await work(queue.shift()!);
  };
  await Promise.all(Array.from({ length: size }, worker));
}
