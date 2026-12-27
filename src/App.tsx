import { useCallback, useEffect, useMemo, useRef, useState, type SetStateAction } from "react";
import { flushSync } from "react-dom";
import { version } from "../package.json";
import { AgenciesDialog } from "./AgenciesDialog";
import { agenciesOf, chosenAgencies, namesOf, rememberAgencies, type AgencyId } from "./agencies";
import { api, pool, type AiError, type Categories, type Changes, type Entry, type Kind, type Problem, type Quality, type Saving, type ScanItem, type Seen } from "./api";
import { Card } from "./Card";
import { CheckDialog } from "./CheckDialog";
import { QualityDialog, type Repair } from "./QualityDialog";
import { ClipEditor } from "./ClipEditor";
import { DonateDialog } from "./DonateDialog";
import { FeedbackDialog } from "./FeedbackDialog";
import { fresh, keep, readFolders, type Folder } from "./folders";
import { Guide } from "./Guide";
import { History } from "./History";
import { BLANK, brandsOf, finds, isBlank, licenseOf, LIMITS, prefixOf, problemOf, releaseOf, repeats, restore, toDraft, toEntry, VIEWS, viewsOf, type Draft, type Item, type Shared, type View } from "./item";
import { Icon, Logo, type IconName } from "./Icons";
import { KeyDialog } from "./KeyDialog";
import { NOWHERE, type License, type Place } from "./license";
import { reportOf } from "./report";
import { RetouchEditor } from "./RetouchEditor";
import { Menu, under, type Action, type Spot } from "./Menu";
import { SettingsDialog } from "./SettingsDialog";
import { lookOf, Looks } from "./similar";
import { fits, limit, spend } from "./spending";
import { countSaved } from "./thanks";
import { NewsDialog } from "./NewsDialog";
import { latest, markRead, unread } from "./news";
import { read } from "./stored";
import { changeLanguage, language, said, t, type Language, type Text } from "./language";
import { NAMES, timesMore, type Chosen } from "./makers";
import { addKeywords, atOnce, checkPictures, checkPrice, dollars, estimate, files, parseKeywords, removeKeywords, roughly } from "./text";
import { CompareDialog, MOST } from "./CompareDialog";
import { Several } from "./Several";
import { joinNotes, readTemplates, storeTemplates, type Template } from "./templates";
import { TemplatesDialog } from "./TemplatesDialog";
import { Tile } from "./Tile";
import { ROW, ROWS, split, useColumns } from "./parts";
import { TrimEditor } from "./TrimEditor";
import { UpdateButton } from "./UpdateButton";
import { Viewer } from "./Viewer";
import { useModal } from "./modal";

/** `part` from 0 to 1 is for long work on one file. */
type Work = { label: Text; done: number; total: number; part?: number };

const EDIT_PAUSE = 400;
/** How often the open folder is checked for new files. */
const LOOK_EVERY = 3000;
/** Files that are read at the same time. More of them would slow down everything else on a weaker computer. */
const AT_ONCE = Math.min(4, Math.max(2, Math.floor(navigator.hardwareConcurrency / 2)));

const stored = (name: string) => localStorage.getItem(name) ?? "";

/** What the language was changed from. The window starts again then, and should look the same. */
type Before = { source?: string; position?: Position; inHistory?: boolean; dialog?: "settings" | "guide" };
/** The open file and the first tile on the screen. */
type Position = { name?: string; top?: { name: string; at: number } };

/** What reading the files has brought since the list was last drawn. `alikes` are new files with the similar ones that were there before. */
type Arrived = { changes: Map<number, Partial<Item>>; done: number; alikes: [number, number[]][] };
const nothing = (): Arrived => ({ changes: new Map(), done: 0, alikes: [] });

/** Each of two similar files knows about the other. */
function joined(all: Record<number, number[]>, found: Arrived["alikes"]) {
  const next = { ...all };
  const own = new Set<number>();
  const add = (id: number, other: number) => {
    if (!own.has(id)) next[id] = [...(next[id] ?? [])];
    own.add(id);
    next[id].push(other);
  };
  for (const [id, same] of found) {
    for (const other of same) {
      add(id, other);
      add(other, id);
    }
  }
  return next;
}

export function App() {
  const [before] = useState<Before>(() => JSON.parse(sessionStorage.getItem("before") ?? "{}"));
  const [chosen, setChosen] = useState<Chosen>(() => read("ai", { maker: "claude", model: "" }));
  // Whether the chosen AI can be asked: it has a key, or a local model.
  const [ready, setReady] = useState(false);
  const { maker } = chosen;
  const [keyOpen, setKeyOpen] = useState(false);
  const [source, setSource] = useState("");
  const [output, setOutput] = useState("");
  const [note, setNote] = useState("");
  const [quality, setQuality] = useState<Quality>(stored("quality") === "precise" ? "precise" : "fast");
  const [saving, setSaving] = useState<Saving>({
    short: stored("short") !== "no",
    silent: stored("silent") === "yes",
    convert: stored("convert") !== "no",
  });
  const [license, setLicense] = useState<License>("commercial");
  const [place, setPlace] = useState<Place>(NOWHERE);
  const [agencies, setAgencies] = useState(chosenAgencies);
  const [agenciesOpen, setAgenciesOpen] = useState(false);
  const shared = useMemo(() => ({ license, place, agencies }), [license, place, agencies]);
  const [items, putItems] = useState<Item[]>([]);
  const [others, setOthers] = useState<Record<string, number>>({});
  const itemsNow = useRef(items);
  itemsNow.current = items;
  const [work, setWork] = useState<Work | null>(null);
  /** Files on their way to the list. Unlike `work`, it does not keep anyone waiting. */
  const [loading, setLoading] = useState<{ done: number; total: number } | null>(null);
  const arriving = useRef(new Map<number, Promise<Partial<Item>>>());
  const [message, setMessage] = useState<{ text: string; error?: boolean; show?: number; limit?: boolean; thanks?: boolean; folder?: string; undo?: () => void } | null>(null);
  const [cost, setCost] = useState(0);
  const [existing, setExisting] = useState<{ ids: number[]; found: number[]; clean?: boolean } | null>(null);
  const [news, setNews] = useState(unread);
  useEffect(markRead, []);
  const [guideOpen, setGuideOpen] = useState(!stored("guide") || before.dialog === "guide");
  const [inHistory, setInHistory] = useState(false);
  /** Without a file, the tools of the whole folder. */
  const [menu, setMenu] = useState<{ at: Spot; id?: number } | null>(null);
  const [viewed, setViewed] = useState<number | null>(null);
  const [checking, setChecking] = useState<number | null>(null);
  /** Files in the window with the results of the check. */
  const [judged, setJudged] = useState<number[]>([]);
  /** Repaired files by the ids of their originals. */
  const [repaired, setRepaired] = useState(new Map<number, number>());
  const [retouching, setRetouching] = useState<number | null>(null);
  const [trimming, setTrimming] = useState<{ id: number; part?: [number, number] } | null>(null);
  /** For each file, the others that look almost the same. */
  const [alikes, setAlikes] = useState<Record<number, number[]>>({});
  const looks = useRef<Looks>(null!);
  looks.current ??= new Looks();
  /** The shown part of the list. A file stays there until the next click, also when it no longer belongs. */
  const [view, setView] = useState<{ name: View; ids: Set<number> } | null>(null);
  /** Found files stay on the list until the next letter too, also when a new description no longer has the words. */
  const [search, setSearch] = useState<{ text: string; ids: Set<number> } | null>(null);
  const searchBox = useRef<HTMLInputElement>(null);
  const [templates, setTemplates] = useState(readTemplates);
  const [templatesOpen, setTemplatesOpen] = useState(false);
  const [comparing, setComparing] = useState<number[]>([]);
  /** Ticked files. While there are any, the tools at the bottom work only on them. */
  const [ticks, setTicks] = useState<ReadonlySet<number>>(new Set());
  const lastTick = useRef<number | null>(null);
  /** The file on the right, and whether the panel shows it, the ticked files or the settings of the whole folder. */
  const [selected, setSelected] = useState<number | null>(null);
  const [tab, setTab] = useState<"file" | "ticked" | "folder">("folder");
  const tabNow = useRef(tab);
  tabNow.current = tab;
  const grid = useRef<HTMLElement>(null);
  const [columns, watched] = useColumns(grid);
  /** Files with descriptions that wait for a yes before new ones replace them. */
  const [replacing, setReplacing] = useState<number[]>([]);
  const [categories, setCategories] = useState<Categories>({ adobe: [], photo: [], video: [] });
  const stop = useRef(false);

  const [folders, setFolders] = useState<Folder[]>([]);
  const foldersNow = useRef(folders);
  /** The folder on the screen, once its files are known. Before that there is nothing to keep. */
  const [opened, setOpened] = useState("");
  const positions = useRef(new Map<string, Position>());
  const [settingsOpen, setSettingsOpen] = useState(before.dialog === "settings");
  const [feedbackOpen, setFeedbackOpen] = useState(false);
  const [donateOpen, setDonateOpen] = useState(false);
  /** Everything that went wrong since the app was opened, for a bug report. */
  const errors = useRef<string[]>([]);
  useEffect(() => {
    if (message?.error) errors.current.push(message.text);
  }, [message]);

  useEffect(() => {
    sessionStorage.removeItem("before");
    chooseAi(chosen);
    api.categories().then(setCategories);
    readFolders().then(changeFolders, (e) => setMessage({ text: String(e), error: true })).then(() => {
      // What was on the screen before the language changed.
      if (!before.source) return;
      if (before.position) positions.current.set(before.source, before.position);
      return openSource(before.source);
    }).then(() => before.inHistory && setInHistory(true));
  }, []);
  function changeFolders(list: Folder[]) {
    foldersNow.current = list;
    setFolders(list);
  }
  const folderOf = (path: string) => foldersNow.current.find((folder) => folder.path === path) ?? fresh(path);
  function keepFolder(folder: Folder) {
    const list = foldersNow.current;
    const known = list.find(({ path }) => path === folder.path);
    if (known && JSON.stringify(known) === JSON.stringify({ ...known, ...folder })) return;
    changeFolders(known ? list.map((one) => (one === known ? folder : one)) : [folder, ...list]);
    return keep(folder).catch((e) => setMessage({ text: String(e), error: true }));
  }
  useEffect(() => localStorage.setItem("quality", quality), [quality]);
  useEffect(() => Object.entries(saving).forEach(([name, on]) => localStorage.setItem(name, on ? "yes" : "no")), [saving]);

  /** News from reading the files. In a folder with thousands of them, showing each one right away would take longer than reading it. */
  const arrived = useRef<Arrived>(nothing());
  const showing = useRef<ReturnType<typeof setTimeout>>(undefined);
  const showArrived = useCallback(() => {
    clearTimeout(showing.current);
    showing.current = undefined;
    const { changes, done, alikes } = arrived.current;
    arrived.current = nothing();
    if (changes.size) putItems((all) => all.map((item) => (changes.has(item.id) ? { ...item, ...changes.get(item.id) } : item)));
    if (done) setLoading((now) => now && { ...now, done: now.done + done });
    if (alikes.length) setAlikes((all) => joined(all, alikes));
  }, []);
  /** The longer the list, the longer it takes to draw, so the rarer it is. */
  const showSoon = () => (showing.current ??= setTimeout(showArrived, Math.max(100, itemsNow.current.length / 20)));
  const updateSoon = (id: number, change: Partial<Item>) => {
    arrived.current.changes.set(id, { ...arrived.current.changes.get(id), ...change });
    showSoon();
  };
  /** Every other change comes after what has arrived before it. */
  const setItems = useCallback((change: SetStateAction<Item[]>) => {
    showArrived();
    putItems(change);
  }, [showArrived]);
  const update = useCallback((id: number, change: Partial<Item>) => {
    setItems((all) => all.map((item) => (item.id === id ? { ...item, ...change } : item)));
  }, []);

  async function compare(id: number, thumb: string) {
    const here = looks.current;
    const look = await lookOf(thumb).catch(() => null);
    // Another folder may be open by now.
    if (!look || here !== looks.current) return;
    const same = await here.find(id, look);
    if (!same.length || here !== looks.current) return;
    arrived.current.alikes.push([id, same]);
    showSoon();
  }

  /** Every change of text goes to the history shortly after typing stops, so nothing is lost on the way out. */
  const known = useRef(new Map<number, string>());
  const pending = useRef<Item[]>([]);
  const flush = useCallback(() => {
    const list = pending.current;
    pending.current = [];
    return Promise.all(list.map((item) => {
      const entry = toEntry(item, shared);
      const text = JSON.stringify(entry);
      if (known.current.get(item.id) === text) return;
      known.current.set(item.id, text);
      return api.remember(item.id, entry).catch((e) => setMessage({ text: String(e), error: true }));
    }));
  }, [shared]);
  /** What belongs to the whole folder goes to the same place as the texts. */
  const keepOpened = useRef<() => unknown>(undefined);
  keepOpened.current = () => {
    if (!opened) return;
    const before = folderOf(opened);
    // Files that Stop kept off the list still have their notes.
    const listed = new Set(items.map((i) => i.name));
    keepFolder({
      ...before,
      output: output === besides(opened) ? "" : output,
      note,
      license,
      place,
      notes: Object.fromEntries([...Object.entries(before.notes).filter(([name]) => !listed.has(name)), ...items.flatMap((i) => (i.note ? [[i.name, i.note]] : []))]),
      extras: Object.fromEntries([...Object.entries(before.extras).filter(([name]) => !listed.has(name)), ...items.flatMap((i) => (i.extra ? [[i.name, i.extra]] : []))]),
      out: [...before.out.filter((name) => !listed.has(name)), ...items.filter((i) => i.out).map((i) => i.name)],
      unsaved: items.filter((i) => !i.out && i.draft && !isBlank(i.draft) && i.status !== "saved").length,
    });
  };
  const lastFlush = useRef(flush);
  lastFlush.current = flush;
  /** Runs soon after the first change and does not wait for a break in the changes, so a power cut takes away less than a second of work. */
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => {
    pending.current = items.filter((i) => i.info && ((i.draft && !isBlank(i.draft)) || i.check !== undefined || i.origin) && i.status !== "saving");
    timer.current ??= setTimeout(() => {
      timer.current = undefined;
      lastFlush.current();
      keepOpened.current?.();
    }, EDIT_PAUSE);
  }, [items, flush, opened, output, note, license, place]);
  /** Keeps everything right now, before something else takes its place on the screen. */
  function keepAll() {
    keepOpened.current?.();
    return lastFlush.current();
  }

  /** One batch: progress counter, a few files at a time, can be stopped. */
  async function run(label: Text, ids: number[], parallel: number, one: (id: number) => Promise<void>) {
    stop.current = false;
    setMessage(null);
    setWork({ label, done: 0, total: ids.length });
    await pool(
      ids,
      parallel,
      async (id) => {
        await one(id);
        setWork((w) => w && { ...w, done: w.done + 1 });
      },
      () => stop.current,
    );
    setWork(null);
  }

  function stopWork() {
    stop.current = true;
    api.clip.stop();
  }

  /** Ends the reading of the files from the last folder. */
  function forget() {
    looks.current.stop();
    looks.current = new Looks();
    showArrived();
    arriving.current = new Map();
    setLoading(null);
  }

  /** Reads the files of one folder: their previews and the texts they already have. */
  function readerOf(folder: Folder, kept: Shared) {
    const here = looks.current;
    const gone = () => here !== looks.current;
    const written: number[] = [];
    const unfinished: number[] = [];
    /** A file with its preview and the texts it already has. */
    const complete = (file: ScanItem, { whole, ...seen }: Seen): Partial<Item> => {
      const { past } = file;
      const texts = past ? null : seen.info.texts;
      if (!whole) unfinished.push(file.id);
      if (!past && !texts) return { ...seen, status: "ready" };
      if (texts) written.push(file.id);
      const item: Partial<Item> = past
        ? { ...seen, ...restore(past), status: past.saved ? "saved" : "described" }
        : { ...seen, draft: toDraft({ ...texts!, adobe: null, shutterstock: [] }), status: "described" };
      if (!item.draft) item.status = "ready";
      known.current.set(file.id, JSON.stringify(toEntry(item as Item, kept)));
      return item;
    };
    const toItem = (file: ScanItem): Item => {
      const { past: _, seen, ...rest } = file;
      return { ...rest, status: "loading", out: folder.out.includes(file.name), note: folder.notes[file.name], extra: folder.extras[file.name], ...(seen && complete(file, seen)) };
    };
    const prepare = async (file: ScanItem) => {
      let change: Partial<Item>;
      try {
        const seen = await api.preview(file.id);
        change = complete(file, seen);
        void compare(file.id, seen.thumb);
      } catch (e) {
        change = { status: "error", error: String(e) };
      }
      updateSoon(file.id, change);
      return change;
    };
    /** The rest of the list can be used in the meantime. */
    const bring = async (files: ScanItem[]) => {
      const answers = new Map<number, (change: Partial<Item>) => void>();
      arriving.current = new Map(files.map(({ id }) => [id, new Promise((resolve) => answers.set(id, resolve))]));
      if (files.length) setLoading({ done: 0, total: files.length });
      await pool(
        files,
        AT_ONCE,
        async (file) => {
          answers.get(file.id)!(await prepare(file));
          if (!gone()) arrived.current.done += 1;
        },
        gone,
      );
      if (gone()) return;
      showArrived();
      setLoading(null);
    };
    /** The AI also asks for these pictures, so a file that cannot be read says so then. */
    const finish = () =>
      pool(
        unfinished,
        2,
        async (id) => {
          const seen = await api.finishPreview(id).catch(() => null);
          if (seen && !gone()) updateSoon(id, { info: seen.info, thumb: seen.thumb });
        },
        gone,
      );
    return { toItem, prepare, bring, finish, gone, written };
  }

  /** Files that somebody put into the open folder go to the end of the list. */
  const watch = useRef<() => Promise<void>>(undefined);
  watch.current = async () => {
    if (!opened || work || loading) return;
    const here = looks.current;
    const found = await api.newFiles(opened, output);
    if (!found.length || here !== looks.current) return;
    const { toItem, bring, finish } = readerOf(folderOf(opened), shared);
    const list = found.map(toItem);
    const added = new Set(ids(list));
    const join = (shown: Set<number>) => new Set([...shown, ...added]);
    setItems((all) => [...all, ...list]);
    setView((now) => now && { ...now, ids: join(now.ids) });
    setSearch((now) => now && { ...now, ids: join(now.ids) });
    const message = { text: t("{n} new {n:file|files} in the folder.", { n: list.length }), show: list[0].id };
    setMessage((now) => (now && items.length ? now : message));
    list.forEach((item) => item.thumb && compare(item.id, item.thumb));
    await bring(found.filter((file) => !file.seen));
    await finish();
  };
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout>;
    const look = async () => {
      const start = Date.now();
      // The folder can be on a disk that is no longer there.
      await watch.current!().catch(() => {});
      // A slow disk gets longer breaks.
      timer = setTimeout(look, Math.max(LOOK_EVERY, 10 * (Date.now() - start)));
    };
    timer = setTimeout(look, LOOK_EVERY);
    return () => clearTimeout(timer);
  }, []);

  async function load(folder: Folder) {
    const from = folder.path;
    const to = folder.output || besides(from);
    const kept = { ...shared, license: folder.license, place: folder.place };
    known.current.clear();
    forget();
    const before = positions.current.get(from);
    setAlikes({});
    setView(null);
    setSearch(null);
    setSelected(null);
    setTicks(new Set());
    setMenu(null);
    setTab("folder");
    setItems([]);
    setOthers({});
    setMessage(null);
    try {
      const found = await api.scan(from, to);
      keepFolder(folder);
      const here = looks.current;
      api.others(from, to).then((others) => here === looks.current && setOthers(others), () => {});
      if (found.length === 0) {
        setWork(null);
        setOpened(from);
        setMessage({ text: t("This folder has no photos or clips that Kadrigo can open."), error: true });
        return;
      }
      const { toItem, prepare, bring, finish, gone, written } = readerOf(folder, kept);
      const list = found.map(toItem);
      setItems(list);
      const last = before && list.find((item) => item.name === before.name);
      if (last) select(last.id);
      const top = before?.top && list.find((item) => item.name === before.top!.name);
      if (top) scrollBack(top.id, before!.top!.at);
      const compared = pool(list.filter((item) => item.thumb), 4, (item) => compare(item.id, item.thumb!), gone);
      const fresh = found.filter((file) => !file.seen);
      // A choice for the whole folder changes the texts from before too, so they all have to be there first.
      const returning = fresh.filter((file) => file.past);
      let done = 0;
      let shown = 0;
      const read = async (file: ScanItem) => {
        await prepare(file);
        done += 1;
        const part = Math.floor((100 * done) / returning.length) / 100;
        if (!gone() && part > shown) setWork({ label: "Loading files", done: 0, total: 0, part: (shown = part) });
      };
      await pool(returning, AT_ONCE, read, gone);
      if (gone()) return;
      showArrived();
      setOpened(from);
      setWork(null);

      // Everything else can already be used while the rest of the files comes in.
      await bring(fresh.filter((file) => !file.past));
      if (gone()) return;
      if (written.length) setMessage((now) => now ?? { text: t("{n} {n:file|files} already had a title, description and keywords.", { n: written.length }), show: Math.min(...written) });
      await compared;
      await finish();
    } catch (e) {
      setWork(null);
      setMessage({ text: String(e), error: true });
    }
  }

  async function pickSource() {
    const picked = await api.pickFolder(t("Folder with originals"), source);
    if (picked) await openSource(picked);
  }

  /** A folder, or files from it, can be dragged onto the window. */
  const [dragged, setDragged] = useState(false);
  const drop = useRef<(paths: string[]) => void>(undefined);
  drop.current = async ([path]) => {
    setInHistory(false);
    await openSource(await api.folderOf(path));
  };
  const free = useRef(true);
  free.current = !work;
  useEffect(() => {
    const listening = api.onDrag((drag) => {
      const possible = free.current && !document.querySelector("dialog[open]");
      setDragged(possible && (drag.type === "enter" || drag.type === "over"));
      if (possible && drag.type === "drop" && drag.paths.length) drop.current?.(drag.paths);
    });
    return () => void listening.then((stop) => stop());
  }, []);

  /** Set after an attempt to close the window in the middle of the work. */
  const [closing, setClosing] = useState(false);
  const beforeClosing = useRef(keepAll);
  beforeClosing.current = keepAll;
  useEffect(() => {
    const listening = api.onClose(async () => {
      setClosing(!free.current);
      if (free.current) await beforeClosing.current();
      return free.current;
    });
    return () => void listening.then((stop) => stop());
  }, []);

  async function openSource(picked: string) {
    setInHistory(false);
    setWork({ label: "Looking for files", done: 0, total: 0 });
    leave();
    // The folder reads these texts back, so they have to be there first.
    await keepAll();
    setOpened("");
    const folder = { ...folderOf(picked), shown: true };
    setSource(picked);
    setOutput(folder.output || besides(picked));
    setNote(folder.note);
    setLicense(folder.license);
    setPlace(folder.place);
    setCost(0);
    await load(folder);
  }

  function goHome() {
    leave();
    keepAll();
    forget();
    setOpened("");
    setInHistory(false);
    setSource("");
    setOutput("");
    setItems([]);
    setNote("");
    setLicense("commercial");
    setPlace(NOWHERE);
    setCost(0);
    setMessage(null);
  }

  /** Texts and notes stay, in case the folder comes back. */
  function removeFolder(folder: Folder) {
    if (folder.path === source) goHome();
    keepFolder({ ...folderOf(folder.path), shown: false });
  }

  /** Remembers where the user was, for the way back. */
  function leave() {
    const name = tab === "file" ? items.find((i) => i.id === selected)?.name : undefined;
    if (!opened) return;
    const visible = (one: Element) => fromTop(one) + one.clientHeight > 0;
    const tile = [...([...(grid.current?.querySelectorAll(".part") ?? [])].find(visible)?.children ?? [])].find(visible);
    const first = tile && listed.find((item) => tile.contains(document.getElementById(`file-${item.id}`)));
    positions.current.set(opened, { name, top: first && { name: first.name, at: fromTop(tile) } });
  }
  const fromTop = (tile: Element) => tile.getBoundingClientRect().top - grid.current!.getBoundingClientRect().top;
  /** Heights of tiles that were not on the screen yet are only estimates, so it takes a few frames to get there. */
  function scrollBack(id: number, at: number, frames = 4) {
    requestAnimationFrame(() => {
      const tile = document.getElementById(`file-${id}`);
      if (!tile || !grid.current) return;
      grid.current.scrollTop += fromTop(tile) - at;
      if (frames > 1) scrollBack(id, at, frames - 1);
    });
  }

  const openPage = (page: Parameters<typeof api.openPage>[0]) => api.openPage(page).catch((e) => setMessage({ text: String(e), error: true }));
  function donate() {
    setDonateOpen(true);
    openPage({ donate: language });
  }

  function closeGuide() {
    localStorage.setItem("guide", "seen");
    setGuideOpen(false);
  }

  async function pickOutput() {
    const picked = await api.pickFolder(t("Folder for the copies"), output);
    if (!picked) return;
    setOutput(picked);
    // The copies were saved somewhere else, so the new folder needs its own.
    if (picked !== output) setItems((all) => all.map((i) => (i.status === "saved" ? { ...i, status: "described" } : i)));
  }

  function pay(price: number) {
    setCost((c) => c + price);
    spend(price);
  }

  async function speak(next: Language) {
    await keepAll();
    leave();
    const now: Before = { source, position: positions.current.get(source), inHistory, dialog: settingsOpen ? "settings" : "guide" };
    sessionStorage.setItem("before", JSON.stringify(now));
    changeLanguage(next);
  }

  function chooseAi(next: Chosen) {
    setChosen(next);
    localStorage.setItem("ai", JSON.stringify(next));
    if (next.maker === "local") setReady(!!next.model);
    else api.hasKey(next.maker).then(setReady);
  }

  async function describe(ids: number[]) {
    let failed = 0;
    let done = 0;
    let limited = false;
    // Files on their way to the AI count too, because their price is known only after the answer.
    let underway = 0;
    const risky: number[] = [];
    let fatal = "";
    const byId = new Map(items.map((item) => [item.id, item]));
    // In a bigger batch the API keeps the instructions after the first photo and the first clip, so the rest cost less.
    const many = ids.length > atOnce(maker);
    const first: Partial<Record<Kind, Promise<unknown>>> = {};
    await run("Describing", ids, atOnce(maker), async (id) => {
      const change = byId.get(id)!.status === "loading" && (await arriving.current.get(id));
      if (change) {
        byId.set(id, { ...byId.get(id)!, ...change });
        // Broken, or with texts of its own.
        if (stop.current || change.status !== "ready") return;
      }
      const { kind } = byId.get(id)!;
      if (many && first[kind]) {
        await first[kind];
        if (stop.current) return;
      }
      // Texts and notes typed while the file was waiting for its turn.
      const now = itemsNow.current.find((item) => item.id === id);
      if (now?.draft && !isBlank(now.draft) && (!byId.get(id)!.draft || isBlank(byId.get(id)!.draft!))) return;
      byId.set(id, { ...byId.get(id)!, note: now?.note });
      const price = estimate([kind], maker, quality);
      if (!fits(underway + price)) {
        limited = true;
        stop.current = true;
        return;
      }
      underway += price;
      update(id, { status: "describing", error: undefined });
      try {
        const answer = api.describe(
          id,
          chosen,
          quality,
          note,
          byId.get(id)!.note ?? "",
          licenseOf(byId.get(id)!, shared) === "editorial" ? { dateline: prefixOf(byId.get(id)!, shared) } : null,
          many,
        );
        first[kind] ??= answer.catch(() => {});
        const result = await answer;
        pay(result.cost);
        done += 1;
        // A closer look is worth more than what the AI noticed in passing.
        const known = byId.get(id)!;
        const { person } = result;
        const item = { ...known, brands: known.check ? known.brands : result.brands, person };
        if (brandsOf(item, shared).length || releaseOf(item, shared)) risky.push(id);
        update(id, { status: "described", brands: item.brands, person, draft: withExtra(toDraft({ ...result.meta, adobe: result.adobe, shutterstock: result.shutterstock }), known.extra) });
      } catch (e) {
        const error = e as AiError;
        pay(error.cost ?? 0);
        failed += 1;
        update(id, { status: "error", error: error.message });
        // Wrong key or no credit: asking about the next files makes no sense.
        if (error.fatal) {
          fatal = error.message;
          stop.current = true;
        }
      }
      underway -= price;
    });
    if (fatal) setMessage({ text: fatal, error: true });
    else if (limited) setMessage({ text: overLimit(done), error: true, limit: true });
    else if (failed) setMessage({ text: t("Could not describe {n} {n:file|files}.", { n: failed }), error: true });
    else if (stop.current) setMessage({ text: t("Stopped.") });
    else if (risky.length) {
      const text = t("{n} {n:file|files} described. Check for brands, readable text or people: {risky}.", { n: done, risky: risky.length });
      setMessage({ text, show: ids.find((id) => risky.includes(id)) });
    } else setMessage({ text: t("{n} {n:file|files} described. Read them through, then save.", { n: done }) });
    // The next thing to do is to read what came back.
    if (done && tabNow.current === "folder") select(ids.find((id) => risky.includes(id)) ?? ids[0]);
  }

  /** Puts a new file on the list and reads it. */
  async function insert(added: Item, from: Item) {
    const { id } = added;
    setItems((all) => all.flatMap((i) => (i.id === from.id ? [i, added] : [i])));
    setView((now) => now && { ...now, ids: new Set([...now.ids, id]) });
    setSearch((now) => now && { ...now, ids: new Set([...now.ids, id]) });
    const seen = await api.preview(id);
    await compare(id, seen.thumb);
    const { info, thumb } = await api.finishPreview(id);
    update(id, { info, thumb });
  }

  const judge = (id: number, problems: Problem[]) =>
    setItems((all) => all.map((i) => (i.id === id && i.info ? { ...i, info: { ...i.info, problems } } : i)));
  /** Only one file at a time has its own progress. */
  const partOf = (alone: boolean) => (part: number) => alone && setWork((w) => w && { ...w, part });

  /** Looks for the problems for which agencies refuse files. Files that were checked before keep their results. */
  async function checkQuality(list: Item[]) {
    const errors: string[] = [];
    const fresh = list.filter((i) => i.info && !i.info.problems);
    await api.begin();
    await run("Checking the files", ids(fresh), 2, async (id) => {
      try {
        judge(id, await api.check(id, partOf(fresh.length === 1)));
      } catch (e) {
        if (!stop.current) errors.push(String(e));
      }
    });
    if (errors.length) setMessage({ text: t("{n} {n:file|files} could not be checked: {error}", { n: errors.length, error: said(errors[0]) }), error: true });
    else if (stop.current) setMessage({ text: t("Stopped.") });
    if (!stop.current) setJudged(ids(list));
  }

  /** Every repaired file takes the place of its original, with the texts it already has. */
  async function repair(list: Repair[]) {
    const jobs = new Map(list.map((job) => [job.item.id, job]));
    let failed = "";
    let done = 0;
    await api.begin();
    await run("Repairing", [...jobs.keys()], 1, async (id) => {
      const { item, problems } = jobs.get(id)!;
      let added: Item | undefined;
      try {
        const { past: _, ...made } = await api.repair(id, problems, output, partOf(jobs.size === 1));
        added = { ...made, status: "loading", license: item.license, place: item.place, note: item.note, extra: item.extra, origin: item.name };
        await insert(added, item);
        const { draft, brands, person, check } = itemsNow.current.find((i) => i.id === id) ?? item;
        update(made.id, { status: draft && !isBlank(draft) ? "described" : "ready", draft: draft && { ...draft }, brands, person, check });
        update(id, { out: true });
        setRepaired((all) => new Map(all).set(id, made.id));
        done++;
        judge(made.id, await api.check(made.id, () => {}));
      } catch (e) {
        if (stop.current) return;
        failed = String(e);
        if (added) update(added.id, { status: "error", error: failed });
      }
    });
    if (failed) setMessage({ text: failed, error: true });
    else setMessage({ text: done ? t("Repaired {n} {n:file|files}.", { n: done }) : t("Stopped. Nothing was saved.") });
    if (done) setJudged([...jobs.keys()]);
  }

  /** Adds a file made by the app right after the one it was made from. */
  async function addMade(label: Text, from: Item, make: (onProgress: (part: number) => void) => Promise<ScanItem>) {
    let added: Item | undefined;
    let failed = "";
    await run(label, [from.id], 1, async () => {
      try {
        const { past: _, ...made } = await make((part) => setWork((w) => w && { ...w, part }));
        added = { ...made, status: "loading", license: from.license, place: from.place, note: from.note, extra: from.extra, origin: from.name };
        await insert(added, from);
        update(made.id, { status: "ready" });
        showFile(made.id);
      } catch (e) {
        failed = String(e);
        if (added) update(added.id, { status: "error", error: failed });
      }
    });
    if (!added && stop.current) setMessage({ text: t("Stopped. Nothing was saved.") });
    else setMessage(failed ? { text: failed, error: true } : { text: t("Saved {name}.", { name: added!.name }), show: added!.id });
  }

  function trim(item: Item, start: number, end: number, changes: Changes) {
    // The AI sees only single frames, so it could not know.
    const from = changes.slower > 1 ? { ...item, note: [item.note, "slow motion"].filter(Boolean).join(", ") } : item;
    return addMade(changes.steady ? "Stabilizing" : changes.degrees ? "Straightening" : "Trimming", from, (onProgress) => api.trim(item.id, start, end, changes, output, onProgress));
  }

  /** The folder with finished files gets the CSV files of the new choice right away. */
  function changeAgencies(chosen: AgencyId[]) {
    setAgencies(chosen);
    rememberAgencies(chosen);
    if (items.some((i) => i.status === "saved")) api.writeCsv(output, chosen).catch((e) => setMessage({ text: String(e), error: true }));
  }

  /** Copies that the option changes have to be saved again. */
  function changeSaving(change: Partial<Saving>, touches: (item: Item) => unknown) {
    setSaving((now) => ({ ...now, ...change }));
    setItems((all) => all.map((i) => (touches(i) && i.status === "saved" ? { ...i, status: "described" } : i)));
  }

  async function checkBrands({ id, info, kind }: Item) {
    if (!fits(checkPrice(info!, kind, maker, quality))) {
      setMessage({ text: overLimit(0), error: true, limit: true });
      return;
    }
    await run("Checking for brands", [id], 1, async () => {
      try {
        const { cost: price, ...found } = await api.checkBrands(id, chosen, quality);
        pay(price);
        update(id, found);
        const count = found.brands.length;
        const text = count ? t("Found {n} {n:brand or label|brands or labels}.", { n: count }) : t("No brands found.");
        setMessage({ text, show: id });
      } catch (e) {
        pay((e as AiError).cost ?? 0);
        setMessage({ text: (e as AiError).message, error: true });
      }
    });
  }

  function writeMyself() {
    setMessage(null);
    if (untouched[0]) showFile(untouched[0].id);
    const blank = new Set(ids(untouched));
    setItems((all) => all.map((item) => (blank.has(item.id) ? { ...item, draft: withExtra(BLANK, item.extra), error: undefined, ...(item.info && { status: item.extra ? ("described" as const) : ("ready" as const) }) } : item)));
  }

  async function askSave(ids: number[]) {
    setMessage(null);
    try {
      const found = await api.prepareSave(ids, output, saving);
      if (found.length) setExisting({ ids, found });
      else await save(ids);
    } catch (e) {
      setMessage({ text: String(e), error: true });
    }
  }

  async function save(ids: number[]) {
    let failed = 0;
    const byId = new Map(items.map((item) => [item.id, item]));
    await run("Saving", ids, 2, async (id) => {
      // With everything that was typed while the file was waiting for its turn.
      const item = itemsNow.current.find((item) => item.id === id)!;
      update(id, { status: "saving", error: undefined });
      try {
        const draft = toDraft(await api.save(id, output, saving, toEntry(item, shared)));
        known.current.set(id, JSON.stringify(toEntry({ ...item, draft }, shared)));
        update(id, { status: "saved", draft });
      } catch (e) {
        failed += 1;
        update(id, { status: "error", error: String(e) });
      }
    });
    const stopped = stop.current;
    try {
      await api.writeCsv(output, agencies);
    } catch (e) {
      setMessage({ text: String(e), error: true });
      return;
    }
    const long = saving.short ? 0 : ids.filter((id) => byId.get(id)!.short).length;
    if (failed) setMessage({ text: t("Could not save {n} {n:file|files}.", { n: failed }), error: true });
    else if (stopped) setMessage({ text: t("Stopped.") });
    else if (long) setMessage({ text: `${t("{n} {n:file|files} saved.", { n: ids.length })} ${t(ODD_NAMES, { n: long })}` });
    else {
      const empty = agencies.includes("shutterstock") && ids.some((id) => byId.get(id)!.kind === "video");
      const csv = agenciesOf(agencies).some((agency) => agency.csv);
      const total = countSaved(ids.length);
      const text = [
        t(csv ? "{n} {n:file|files} saved, with CSV files." : "{n} {n:file|files} saved.", { n: ids.length }),
        ...(empty ? [t("Clips on Shutterstock need the CSV.")] : []),
        ...(total ? [t("That makes {n} files done with Kadrigo.", { n: total })] : []),
      ].join(" ");
      setMessage({ text, thanks: !!total, folder: output });
    }
  }

  /** For those who send the originals and need only the texts. */
  async function saveCsv() {
    setMessage(null);
    const texts = complete.map((item): [number, Entry] => [item.id, toEntry(item, shared)]);
    try {
      await api.writeCsvOnly(texts, agencies);
      const [short, convert] = [complete.filter((i) => i.short).length, complete.filter((i) => i.info?.fix).length];
      const notes = [
        ...(short ? [t(ODD_NAMES, { n: short })] : []),
        ...(convert ? [t("Agencies may refuse the format of {n} {n:file|files}. Save makes converted copies.", { n: convert })] : []),
      ];
      setMessage({ text: [t("CSV for {n} {n:file|files} saved next to the originals.", { n: texts.length }), ...notes].join(" "), folder: source });
    } catch (e) {
      setMessage({ text: String(e), error: true });
    }
  }

  async function askClean(ids: number[]) {
    setMessage(null);
    try {
      const found = await api.prepareSave(ids, cleaned(source));
      if (found.length) setExisting({ ids, found, clean: true });
      else await clean(ids);
    } catch (e) {
      setMessage({ text: String(e), error: true });
    }
  }

  async function clean(ids: number[]) {
    let done = 0;
    let failed = 0;
    await run("Removing metadata", ids, 2, async (id) => {
      try {
        await api.clean(id, cleaned(source));
        update(id, { error: undefined });
        done += 1;
      } catch (e) {
        failed += 1;
        update(id, { error: String(e) });
      }
    });
    if (failed) setMessage({ text: t("Could not remove metadata from {n} {n:file|files}.", { n: failed }), error: true, folder: done ? cleaned(source) : undefined });
    else setMessage({ text: `${stop.current ? `${t("Stopped.")} ` : ""}${t("{n} {n:copy|copies} without metadata saved in “{folder}”.", { n: done, folder: nameOf(cleaned(source)) })}`, folder: cleaned(source) });
  }

  const edit = useCallback((id: number, draft: Draft) => update(id, { draft, status: isBlank(draft) ? "ready" : "described", error: undefined }), [update]);
  /** Another license or place changes the description, so a saved file has to be saved again. */
  const set = useCallback((id: number, change: Pick<Item, "license" | "place">) => {
    setItems((all) =>
      all.map((item) => (item.id === id ? { ...item, ...change, status: item.status === "saved" ? "described" : item.status } : item)),
    );
  }, []);
  const setAbout = useCallback((id: number, note: string) => update(id, { note }), [update]);
  const hideBrands = useCallback((id: number) => update(id, { brands: [], check: null }), [update]);
  const hidePerson = useCallback((id: number) => update(id, { person: false }), [update]);
  function setAll(change: { license?: License; place?: Partial<Place> }) {
    if (change.license) setLicense(change.license);
    if (change.place) setPlace({ ...place, ...change.place });
    const cleared = Object.fromEntries(Object.keys(change.place ?? {}).map((name) => [name, ""]));
    setItems((all) =>
      all.map((item) => ({
        ...item,
        // A choice for the whole folder replaces the choices made for single files.
        license: change.license ? undefined : item.license,
        place: item.place && { ...item.place, ...cleared },
        status: item.status === "saved" && (change.license || licenseOf(item, shared) === "editorial") ? "described" : item.status,
      })),
    );
  }
  /** Changes many files in one go. The message about it can take it back. */
  function changeMany(list: Item[], change: (item: Item) => Partial<Item> | undefined, tell: (count: number) => string, alsoUndo?: () => void) {
    const changed = new Map<number, { before: Item; after: Item }>();
    for (const before of list) {
      const next = change(before);
      if (next) changed.set(before.id, { before, after: { ...before, status: before.status === "saved" ? "described" : before.status, ...next } });
    }
    const swap = (from: "before" | "after", to: "before" | "after") =>
      setItems((all) =>
        all.map((item) => {
          const pair = changed.get(item.id);
          // What the user has changed since then stays.
          if (!pair || item.draft !== pair[from].draft || item.license !== pair[from].license) return item;
          const { draft, extra, license, note, place, person, status, error } = pair[to];
          // A file that has been loaded in the meantime stays loaded.
          return { ...item, draft, extra, license, note, place, person, ...(item.status === pair[from].status && { status, error }) };
        }),
      );
    swap("before", "after");
    const undo = () => {
      swap("after", "before");
      alsoUndo?.();
      setMessage({ text: t("Undone.") });
    };
    setMessage({ text: tell(changed.size), undo: changed.size ? undo : undefined });
  }
  const withTexts = (list: Item[]) => list.filter((i) => i.info && i.draft && !isBlank(i.draft));
  function changeKeywords(list: Item[], change: (text: string) => string) {
    const next = (item: Item) => {
      const keywords = change(item.draft!.keywords);
      // What is removed must not come back with the next description.
      const left = parseKeywords(change(item.extra ?? ""));
      const extra = parseKeywords(item.extra ?? "").filter((word) => left.includes(word)).join(", ");
      if (keywords !== parseKeywords(item.draft!.keywords).join(", ")) return { extra, draft: { ...item.draft!, keywords }, status: "described" as const, error: undefined };
    };
    changeMany(withTexts(list), next, (n) => (n ? t("Keywords changed in {n} {n:file|files}.", { n }) : t("No keywords to change.")));
  }
  function changeCategories(change: Partial<Draft>) {
    changeMany(withTexts(ticked), (item) => ({ draft: { ...item.draft!, ...change }, status: "described", error: undefined }), (n) => t("Categories changed in {n} {n:file|files}.", { n }));
  }
  function copyToTicked(from: Item) {
    const next = (item: Item): Partial<Item> => {
      // Photos and clips have different lists at Shutterstock.
      const shutterstock = from.draft!.shutterstock.filter((name) => categories[item.kind].includes(name));
      return { draft: { ...from.draft!, shutterstock }, person: from.person, status: "described", error: undefined };
    };
    changeMany(ticked.filter((i) => i.info && i.id !== from.id), next, (n) => t("Description copied to {n} {n:file|files}. Change the titles, because agencies may refuse identical ones.", { n }));
  }
  /** Without ticked files the place and the note go to the whole folder. */
  function applyTemplate({ name, keywords, note: added, city, country }: Template) {
    const words = parseKeywords(keywords);
    const list = ticked.length ? ticked : used;
    const spot = { ...(city.trim() && { city: city.trim() }), ...(country.trim() && { country: country.trim() }) };
    const cleared = Object.fromEntries(Object.keys(spot).map((name) => [name, ""]));
    const next = (item: Item): Partial<Item> => {
      const draft = words.length && item.draft ? { ...item.draft, keywords: addKeywords(item.draft.keywords, words, LIMITS.keywords) } : item.draft;
      const placed = Object.keys(spot).length > 0;
      const same = draft?.keywords === item.draft?.keywords && !(placed && licenseOf(item, shared) === "editorial");
      return {
        draft,
        extra: words.length ? addKeywords(item.extra ?? "", words, LIMITS.keywords) : item.extra,
        // The place of the whole folder replaces the places of single files.
        place: placed && (ticked.length || item.place) ? { ...NOWHERE, ...item.place, ...(ticked.length ? spot : cleared) } : item.place,
        ...(ticked.length > 0 && { note: joinNotes(item.note ?? "", added) }),
        ...(same && { status: item.status }),
      };
    };
    const before = { note, place };
    const after = { note: joinNotes(note, added), place: { ...place, ...spot } };
    if (!ticked.length) {
      setNote(after.note);
      setPlace(after.place);
    }
    const later = words.length > 0 && list.some((i) => !i.draft);
    const tell = (n: number) => [t("Template “{name}” added to {n} {n:file|files}.", { name, n }), ...(later ? [t("Files without a description get the keywords once they are described.")] : [])].join(" ");
    changeMany(list, next, tell, () => {
      if (ticked.length) return;
      setNote((now) => (now === after.note ? before.note : now));
      setPlace((now) => (now === after.place ? before.place : now));
    });
  }
  function changeTemplates(list: Template[]) {
    setTemplates(list);
    storeTemplates(list);
  }
  function licenseTicked(license: License) {
    changeMany(ticked, (item) => (licenseOf(item, shared) === license ? undefined : { license }), (n) => t("License changed in {n} {n:file|files}.", { n }));
  }
  function placeTicked(change: Partial<Place>) {
    const all = new Set(ids(ticked));
    setItems((list) => list.map((i) => (all.has(i.id) ? { ...i, place: { ...NOWHERE, ...i.place, ...change }, status: i.status === "saved" ? "described" : i.status } : i)));
  }
  function noteTicked(note: string) {
    const all = new Set(ids(ticked));
    setItems((list) => list.map((i) => (all.has(i.id) ? { ...i, note } : i)));
  }
  function leaveOutMany(list: number[], out: boolean) {
    const all = new Set(list);
    setItems((list) => list.map((i) => (all.has(i.id) ? { ...i, out } : i)));
  }
  const describeOne = useRef(describe);
  describeOne.current = describe;
  const copyTexts = useCallback((id: number) => {
    setItems((all) => {
      const from = all.find((i) => i.name === all.find((item) => item.id === id)?.origin);
      return from?.draft ? all.map((i) => (i.id === id ? { ...i, draft: { ...from.draft! }, person: from.person, status: "described" } : i)) : all;
    });
    setMessage({ text: t("Copied. Make sure it still fits this file."), show: id });
  }, []);
  const leaveOut = useCallback(
    (id: number, out: boolean) => {
      update(id, { out });
    },
    [update],
  );
  const select = useCallback((id: number) => {
    setSelected(id);
    setTab("file");
  }, []);
  const tickNow = useRef<(id: number, range: boolean) => void>(undefined);
  tickNow.current = (id, range) => {
    const next = new Set(ids(ticked));
    const from = range ? listed.findIndex((i) => i.id === lastTick.current) : -1;
    if (from >= 0) {
      const to = listed.findIndex((i) => i.id === id);
      listed.slice(Math.min(from, to), Math.max(from, to) + 1).forEach((i) => next.add(i.id));
    } else if (!next.delete(id)) next.add(id);
    lastTick.current = id;
    tick(next);
  };
  const tickOne = useCallback((id: number, range: boolean) => tickNow.current!(id, range), []);
  function tick(next: Set<number>) {
    setTicks(next);
    setTab((now) => (next.size ? "ticked" : now === "ticked" ? (current ? "file" : "folder") : now));
  }
  function showFile(id: number) {
    flushSync(() => {
      if (view && !view.ids.has(id)) setView(null);
      if (search && !search.ids.has(id)) setSearch(null);
      select(id);
    });
    document.getElementById(`file-${id}`)?.scrollIntoView({ block: "center" });
  }
  const openMenu = useCallback((id: number, at: Spot) => {
    if (!ticksNow.current.has(id)) select(id);
    setMenu({ at, id });
  }, [select]);
  const compareThese = useCallback((list: number[]) => setComparing(list.slice(0, MOST)), []);
  const openTrim = useCallback((id: number, part?: [number, number]) => setTrimming({ id, part }), []);
  const openFaults = useCallback((id: number) => setJudged([id]), []);
  const again = useCallback((id: number) => void describeOne.current([id]), []);

  // Empty fields opened for typing can still go to the AI.
  const used = useMemo(() => items.filter((i) => !i.out), [items]);
  const warnings = useMemo(() => repeats(used, alikes), [used, alikes]);
  const listed = items.filter((item) => (!view || view.ids.has(item.id)) && (!search || search.ids.has(item.id)));
  /** Files outside the shown part of the list do not count, so nothing happens to a file that is not on the screen. */
  const ticked = ticks.size ? listed.filter((i) => ticks.has(i.id)) : [];
  const ticksNow = useRef(ticks);
  ticksNow.current = ticks;
  /** What the buttons at the bottom work on. */
  const scope = ticked.length ? ticked.filter((i) => !i.out) : used;
  const waiting = scope.filter((i) => isWaiting(i) && (!i.draft || isBlank(i.draft)));
  const untouched = waiting.filter((i) => !i.draft);
  const unsaved = scope.filter((i) => i.draft && !problemOf(i, shared) && i.status !== "saved");
  const toJudge = scope.filter((i) => i.info);
  const failed = items.find((i) => i.status === "error");
  const toCheck = items.find((i) => i.id === checking);
  const inQuality = items.filter((i) => judged.includes(i.id));
  const toRetouch = items.find((i) => i.id === retouching);
  const toTrim = items.find((i) => i.id === trimming?.id);
  const inView = items.find((i) => i.id === viewed);
  const current = items.find((i) => i.id === selected);
  const show = message?.error ? failed?.id : message?.show;
  const parts = useMemo(() => {
    const parts = new Map<View, number[]>(VIEWS.map((name) => [name, []]));
    for (const item of items) for (const name of viewsOf(item, shared, saving.convert, warnings.get(item.id))) parts.get(name)!.push(item.id);
    return parts;
  }, [items, shared, saving.convert, warnings]);
  const toLookAt = useMemo(() => new Set(parts.get("To check")), [parts]);
  const described = new Set(items.filter((i) => i.draft && !isBlank(i.draft)).map((i) => i.name));
  const texts = withTexts(scope);
  const complete = texts.filter((i) => !problemOf(i, shared));
  const finished = scope.filter((i) => i.status === "saved");
  const saved = finished.length > 0;
  const ids = (list: Item[]) => list.map((i) => i.id);

  const priceOf = (list: Item[]) => dollars(maker === "local" ? 0 : estimate(list.map((i) => i.kind), maker, quality));

  function fileTools(item: Item): Action[][] {
    const busy = !!work;
    const { id } = item;
    if (item.out) return [[{ icon: "undo", label: t("Put back"), disabled: busy, run: () => leaveOut(id, false) }]];
    const empty = !item.draft || isBlank(item.draft);
    const commercial = licenseOf(item, shared) === "commercial";
    return [
      item.info ? [
        ...(ready ? [{ icon: "again" as const, label: empty ? t("Describe with AI") : t("Describe again"), disabled: busy, run: () => again(id) }] : []),
        ...(ready && maker !== "local" && commercial ? [{ icon: "search" as const, label: t("Check for brands"), disabled: busy, run: () => setChecking(id) }] : []),
      ] : [],
      item.info ? [
        ...(item.kind === "video" ? [{ icon: "trim" as const, label: t("Trim"), disabled: busy, run: () => openTrim(id) }] : []),
        { icon: "check", label: t("Check before upload"), title: t("Finds shake, noise, bad light and a tilted horizon"), disabled: busy, run: () => checkQuality([item]) },
        { icon: "retouch", label: t("Retouch"), disabled: busy, run: () => setRetouching(id) },
        { icon: "clean", label: t("Remove metadata"), title: t("Saves a copy without descriptions, camera data, date and place. The original stays as it is."), disabled: busy, run: () => askClean([id]) },
      ] : [],
      [{ icon: "leave", label: t("Leave out"), title: t("The file stays in its folder"), disabled: busy, run: () => leaveOut(id, true) }],
    ];
  }
  /** For the ticked files, or for the whole folder when there are none. */
  function manyTools(): Action[][] {
    const busy = !!work;
    const n = ticked.length;
    return [
      [
        ...(ready && texts.length > (n ? 0 : 1) ? [{ icon: "again" as const, label: n ? t("Describe {n} {n:file|files} again", { n: texts.length }) : t("Describe all again"), disabled: busy, run: () => setReplacing(ids(texts)) }] : []),
        ...(complete.length && agenciesOf(agencies).some((agency) => agency.csv) ? [{ icon: "agency" as const, label: t("Save only the CSV"), title: t("Puts the CSV files next to the originals. No copies are made."), disabled: busy, run: saveCsv }] : []),
        ...(toJudge.length ? [{ icon: "check" as const, label: t("Check {n} {n:file|files} before upload", { n: toJudge.length }), title: t("Finds shake, noise, bad light and a tilted horizon"), disabled: busy, run: () => checkQuality(toJudge) }] : []),
        ...(scope.length ? [{ icon: "clean" as const, label: t("Remove metadata from {n} {n:file|files}", { n: scope.length }), title: t("Saves copies without descriptions, camera data, date and place. The originals stay as they are."), disabled: busy, run: () => askClean(ids(scope)) }] : []),
      ],
      n > 1 && n <= MOST ? [{ icon: "search", label: t("Compare"), run: () => setComparing(ids(ticked)) }] : [],
      n ? [
        ...(scope.length ? [{ icon: "leave" as const, label: t("Leave out {n} {n:file|files}", { n: scope.length }), title: t("The files stay in their folder"), disabled: busy, run: () => leaveOutMany(ids(ticked), true) }] : []),
        ...(scope.length < n ? [{ icon: "undo" as const, label: t("Put back {n} {n:file|files}", { n: n - scope.length }), disabled: busy, run: () => leaveOutMany(ids(ticked), false) }] : []),
      ] : [
        ...(saved ? [{ icon: "folder" as const, label: t("Open folder with copies"), run: () => showFolder(output) }] : []),
        { icon: "undo", label: t("Reload files"), disabled: busy, run: () => openSource(source) },
      ],
    ];
  }

  const showFolder = (path: string) => api.openFolder(path).catch((e) => setMessage({ text: String(e), error: true }));

  function step(by: number) {
    const next = listed[listed.findIndex((i) => i.id === selected) + by];
    if (!next) return;
    select(next.id);
    document.getElementById(`file-${next.id}`)?.scrollIntoView({ block: "nearest" });
  }
  const find = (text: string) => setSearch(text.trim() ? { text, ids: new Set(ids(items.filter(finds(text)))) } : null);
  /** Arrows move between the pictures, Page Up and Page Down also work while typing. */
  function onKeys(e: React.KeyboardEvent) {
    const typing = (e.target as Element).closest("input:not([type=checkbox], [type=radio]), textarea, select, dialog");
    if (e.key.toLowerCase() === "a" && e.ctrlKey && !typing) {
      e.preventDefault();
      return tick(new Set(ids(listed)));
    }
    if (e.key.toLowerCase() === "f" && e.ctrlKey) {
      e.preventDefault();
      return searchBox.current?.select();
    }
    if (e.key === "Escape" && ticked.length && !typing) return tick(new Set());
    const inGrid = grid.current?.contains(e.target as Node);
    const by = { PageUp: -1, PageDown: 1, ...(inGrid && { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -columns, ArrowDown: columns }) }[e.key];
    if (!by) return;
    e.preventDefault();
    flushSync(() => step(by));
    if (inGrid) grid.current?.querySelector<HTMLElement>("[aria-pressed=true]")?.focus();
  }

  const templatePicker = (
    <Section title={t("Templates")} action={<button className="link" onClick={() => setTemplatesOpen(true)}>{templates.length ? t("Edit") : t("Add")}</button>}>
      {templates.length ? (
        <fieldset className="presets" disabled={!!work || !!loading}>
          {templates.map((one) => <button key={one.id} title={[one.keywords, one.note, one.city, one.country].filter(Boolean).join("\n")} onClick={() => applyTemplate(one)}>{one.name}</button>)}
        </fieldset>
      ) : (
        <p className="hint">{t("Keywords, notes and places that you use often, added with one click.")}</p>
      )}
    </Section>
  );
  const folderPanel = (
    <div className="panel">
      <Section title={t("Folders")}>
        <Folder label={t("Originals")} path={source} onPick={pickSource} disabled={!!work} />
        {Object.keys(others).length > 0 && (
          <p className="hint">
            {t("Not on the list:")} {Object.entries(others).map(([type, count]) => `${count} ${type}`).join(", ")}
          </p>
        )}
        <Folder label={t("Save copies to")} path={output} onPick={pickOutput} disabled={!!work} />
      </Section>

      {items.length > 0 && (
        <Section title={t("License")}>
          <fieldset className="segments" disabled={!!work} aria-label={t("License")}>
            <label>
              <input type="radio" checked={license === "commercial"} onChange={() => setAll({ license: "commercial" })} /> {t("Commercial")}
            </label>
            <label>
              <input type="radio" checked={license === "editorial"} onChange={() => setAll({ license: "editorial" })} /> {t("Editorial")}
            </label>
          </fieldset>
          {license === "editorial" && (
            <fieldset className="place" disabled={!!work}>
              <input aria-label={t("City for all files")} placeholder={t("City")} value={place.city} onChange={(e) => setAll({ place: { city: e.target.value } })} />
              <input aria-label={t("Country for all files")} placeholder={t("Country")} value={place.country} onChange={(e) => setAll({ place: { country: e.target.value } })} />
              <input aria-label={t("Date for all files")} title={t("Leave empty to use the date from each file")} type="date" value={place.date} onChange={(e) => setAll({ place: { date: e.target.value } })} />
            </fieldset>
          )}
        </Section>
      )}

      {items.length > 0 && ready && (
        <Section title={t("AI")}>
          <label className="field">
            <span>
              {t("Notes for the AI")} <span className="hint">{t("optional")}</span>
            </span>
            <textarea rows={3} placeholder={t("Baltic Sea near Łeba, September, drone")} title={t("Descriptions are in English. If you need another language, say so here.")} value={note} onChange={(e) => setNote(e.target.value)} />
          </label>
          {maker === "local" ? (
            <p className="hint">{t("{model} on this computer, free", { model: chosen.model })}</p>
          ) : (
            <fieldset className="segments" disabled={!!work} aria-label={t("Quality")}>
              <label>
                <input type="radio" checked={quality === "fast"} onChange={() => setQuality("fast")} /> {t("Fast")}
              </label>
              <label>
                <input type="radio" checked={quality === "precise"} onChange={() => setQuality("precise")} /> {t("Precise")}
                <span className="hint">{t("{n}× the price", { n: timesMore(maker) })}</span>
              </label>
            </fieldset>
          )}
        </Section>
      )}

      {items.length > 0 && (
        <Section title={t("Check before upload")}>
          <p className="hint">{t("Finds shake, noise, bad light and a tilted horizon, and repairs them. On this computer, without AI and for free.")}</p>
          <button disabled={!!work || !!loading || !used.some((i) => i.info)} onClick={() => checkQuality(used.filter((i) => i.info))}>
            <Icon name="check" /> {t("Check {n} {n:file|files}", { n: used.length })}
          </button>
        </Section>
      )}

      {items.length > 0 && templatePicker}

      {withTexts(used).length > 1 && <BulkKeywords title={t("Keywords in all files")} disabled={!!work || !!loading} onChange={(change) => changeKeywords(used, change)} />}

    </div>
  );

  return (
    <div className="shell">
      <aside className="side">
        <header>
          <h1><Logo /> <span>Kadrigo</span></h1>
          <UpdateButton busy={!!work} onLeave={keepAll} onDownload={() => openPage("download")} />
        </header>
        <nav aria-label={t("Main")}>
          <NavButton icon="home" label={t("Home")} current={!source && !inHistory} disabled={!!work} onClick={goHome} />
          <NavButton icon="history" label={t("History")} current={inHistory} onClick={() => (flush(), setInHistory(true))} />
        </nav>
        <nav aria-label={t("Folders")} className="folders">
          {folders.some((folder) => folder.shown) && <h3>{t("Folders")}</h3>}
          {folders.filter((folder) => folder.shown).map((folder) => {
            const here = folder.path === source;
            const unsaved = folder.unsaved ? t("{n} {n:file|files} not saved yet", { n: folder.unsaved }) : "";
            return (
              <div key={folder.path}>
                <button aria-label={folder.path} title={[folder.path, unsaved].filter(Boolean).join("\n")} aria-current={here && !inHistory ? "page" : undefined} disabled={!!work && !here} onClick={() => (here ? setInHistory(false) : openSource(folder.path))}>
                  <Icon name="folder" /> <i>{nameOf(folder.path).slice(0, 2)}</i> <span>{nameOf(folder.path)}</span>
                  {unsaved && <b aria-label={unsaved}>{folder.unsaved}</b>}
                </button>
                <button className="remove" aria-label={t("Remove {name} from the list", { name: folder.path })} title={t("Remove from the list. The files and their descriptions stay.")} disabled={!!work} onClick={() => removeFolder(folder)}><Icon name="close" /></button>
              </div>
            );
          })}
        </nav>
        <nav aria-label={t("App")}>
          <NavButton icon="agency" label={t("Agencies")} disabled={!!work} onClick={() => setAgenciesOpen(true)} />
          {!ready && <NavButton icon="key" label={t("Set up AI")} onClick={() => setKeyOpen(true)} />}
          <NavButton icon="guide" label={t("Guide")} onClick={() => setGuideOpen(true)} />
          <NavButton icon="talk" label={t("Feedback")} onClick={() => setFeedbackOpen(true)} />
          <NavButton icon="settings" label={t("Settings")} onClick={() => setSettingsOpen(true)} />
          <div className="last">
            <span className="hint version">{version} alpha</span>
            <button className="donate" aria-label={t("Donate")} title={t("Kadrigo is free. If you find it useful, you can support it.")} onClick={donate}>
              <Icon name="heart" /> <span>{t("Donate")}</span>
            </button>
          </div>
        </nav>
      </aside>

      {inHistory && <History changes={described.size + finished.length} busy={!!work} onOpen={openSource} />}
      {!source && (
        <main className="landing" hidden={inHistory}>
          <Home onPick={pickSource} message={message?.error ? said(message.text) : ""} />
        </main>
      )}
      {source && (
        <main className="work" hidden={inHistory} onKeyDown={onKeys}>
          <header className="title">
            <h2 title={source}>{nameOf(source)}</h2>
            {items.length > 1 && (
              <input ref={searchBox} type="search" aria-label={t("Search files")} placeholder={t("Search")} title={t("Finds names, titles, descriptions and keywords")} value={search?.text ?? ""} onChange={(e) => find(e.target.value)} />
            )}
            {items.length > 1 && (
              <label className="tick-all">
                <input
                  type="checkbox"
                  ref={(box) => { if (box) box.indeterminate = ticked.length > 0 && ticked.length < listed.length; }}
                  checked={ticked.length > 0 && ticked.length === listed.length}
                  onChange={() => tick(new Set(ticked.length === listed.length ? [] : ids(listed)))}
                />
                {ticked.length ? t("Selected: {n}", { n: ticked.length }) : t("Select all")}
              </label>
            )}
            {items.length > 1 && (
              <nav className="views" aria-label={t("Show")}>
                {VIEWS.filter((name) => parts.get(name)!.length || name === "All").map((name) => (
                  <button
                    key={name}
                    aria-pressed={name === (view?.name ?? "All")}
                    onClick={() => setView(name === "All" ? null : { name, ids: new Set(parts.get(name)) })}
                  >
                    {t(name)} <span className="count">{parts.get(name)!.length}</span>
                  </button>
                ))}
              </nav>
            )}
          </header>

          <section className="tiles" aria-label={t("Files")} ref={watched} onContextMenu={(e) => (e.preventDefault(), setMenu({ at: { x: e.clientX, y: e.clientY } }))}>
            {search && !listed.length && <p className="hint">{t("Nothing found.")}</p>}
            {split(listed, columns * ROWS).map((part, at) => (
              <div key={at} className="part" style={{ containIntrinsicSize: `auto ${Math.ceil(part.length / columns) * ROW}px` }}>
                {part.map((item) => (
                  <Tile key={item.id} item={item} current={tab === "file" && item.id === selected} ticked={ticks.has(item.id)} check={toLookAt.has(item.id)} onSelect={select} onTick={tickOne} onView={setViewed} onMenu={openMenu} />
                ))}
              </div>
            ))}
          </section>

          {(items.length > 0 || work || message) && (
            <footer className="bar">
              <div className="state" aria-live="polite">
                {work ? (
                  <>
                    <span>{stateOf(work)}</span>
                    <progress value={work.part ?? (work.total ? work.done : undefined)} max={work.part !== undefined ? 1 : work.total || undefined} />
                  </>
                ) : message ? (
                  <>
                    <span className={message.error ? "error" : ""}>{said(message.text)}</span>
                    {show !== undefined && (
                      <button className="link" onClick={() => showFile(show)}>
                        {t("Show")}
                      </button>
                    )}
                    {message.folder && <button className="link" onClick={() => showFolder(message.folder!)}>{t("Open folder")}</button>}
                    {message.undo && !work && <button className="link" onClick={message.undo}>{t("Undo")}</button>}
                    {message.thanks && <button className="link" onClick={donate}>{t("Support Kadrigo")}</button>}
                    {message.limit && <button className="link" onClick={() => setKeyOpen(true)}>{t("Change the limit")}</button>}
                  </>
                ) : (
                  <span>
                    {files(scope.length)}
                    {waiting.length > 0 && ready && maker !== "local" && `, ${t("{price} with AI", { price: roughly(estimate(waiting.map((i) => i.kind), maker, quality)) })}`}
                  </span>
                )}
                {loading && (
                  <span className="hint">
                    {t("Loading {done} of {total}", loading)}
                    {!work && <progress aria-label={t("Loading files")} value={loading.done} max={loading.total} />}
                  </span>
                )}
                {cost > 0 && <span className="hint">AI: {dollars(cost)}</span>}
              </div>
              {work ? (
                work.total > 0 && <button onClick={stopWork}>{t("Stop")}</button>
              ) : (
                <>
                  {items.length > 0 && (
                    <button className="square" aria-haspopup="menu" aria-label={ticked.length ? t("More options for the selected files") : t("More options for the folder")} title={ticked.length ? t("More options for the selected files") : t("More options for the folder")} onClick={(e) => setMenu({ at: under(e.currentTarget) })}><Icon name="more" /></button>
                  )}
                  {untouched.length > 0 && <button onClick={writeMyself}>{t("Write myself")}</button>}
                  {waiting.length > 0 && (
                    <button
                      className={untouched.length ? "primary" : ""}
                      onClick={() => (ready ? describe(ids(waiting)) : setKeyOpen(true))}
                    >
                      {ready ? t("Describe {n} {n:file|files} with AI", { n: waiting.length }) : t("Use AI")}
                    </button>
                  )}
                  {unsaved.length > 0 && (
                    <button className={untouched.length ? "" : "primary"} onClick={() => askSave(ids(unsaved))}>{t("Save {n} {n:file|files}", { n: unsaved.length })}</button>
                  )}
                  {saved && !ticked.length && !waiting.length && !unsaved.length && (
                    <button className="primary" onClick={goHome}>{t("Describe another folder")}</button>
                  )}
                </>
              )}
            </footer>
          )}

          {items.length > 0 && (
            <aside className="inspector" aria-label={t("Details")}>
              <div className="tabs" role="tablist">
                <button role="tab" aria-selected={tab === "file"} onClick={() => (current ? setTab("file") : listed[0] && select(listed[0].id))}>{t("File")}</button>
                {ticked.length > 0 && <button role="tab" aria-selected={tab === "ticked"} onClick={() => setTab("ticked")}>{t("Selected: {n}", { n: ticked.length })}</button>}
                <button role="tab" aria-selected={tab === "folder" || (tab === "ticked" && !ticked.length)} onClick={() => setTab("folder")}>{t("Whole folder")}</button>
              </div>
              {tab === "ticked" && ticked.length > 0 ? (
                <Several
                  items={ticked}
                  source={withTexts(ticked).find((i) => i.id === selected) ?? withTexts(ticked)[0]}
                  shared={shared}
                  categories={categories}
                  busy={!!work}
                  ready={ready}
                  templates={templatePicker}
                  keywords={<BulkKeywords title={t("Keywords in the selected files")} disabled={!!work} onChange={(change) => changeKeywords(ticked, change)} />}
                  onNote={noteTicked}
                  onCopy={copyToTicked}
                  onCategories={changeCategories}
                  onLicense={licenseTicked}
                  onPlace={placeTicked}
                  onClear={() => tick(new Set())}
                />
              ) : tab === "file" && current ? (
                <Card key={current.id} item={current} at={listed.indexOf(current)} of={listed.length} onStep={step} shared={shared} saving={saving} categories={categories} ready={ready} busy={!!work} onEdit={edit} onSet={set} onNote={setAbout} onHideBrands={hideBrands} onHidePerson={hidePerson} onDescribe={again} onView={setViewed} onCopy={described.has(current.origin ?? "") ? copyTexts : undefined} onTrim={openTrim} onMenu={openMenu} onLeaveOut={leaveOut} warning={warnings.get(current.id)} onFaults={openFaults} onCompare={compareThese} />
              ) : folderPanel}
            </aside>
          )}
        </main>
      )}

      {menu && (
        <Menu
          at={menu.at}
          label={menu.id !== undefined && !ticks.has(menu.id) ? t("File") : ticked.length ? t("Selected: {n}", { n: ticked.length }) : t("Whole folder")}
          groups={menu.id === undefined || ticks.has(menu.id) ? manyTools() : fileTools(items.find((i) => i.id === menu.id)!)}
          onClose={() => setMenu(null)}
        />
      )}
      {dragged && <div className="drop">{t("Drop to open this folder")}</div>}
      {keyOpen && <KeyDialog chosen={chosen} onChange={chooseAi} onClose={() => setKeyOpen(false)} />}
      {agenciesOpen && <AgenciesDialog chosen={agencies} onChange={changeAgencies} onClose={() => setAgenciesOpen(false)} />}
      {settingsOpen && (
        <SettingsDialog
          version={version}
          chosen={chosen}
          ready={ready}
          agencies={namesOf(agenciesOf(agencies))}
          busy={!!work}
          saving={saving}
          onShort={(short) => changeSaving({ short }, (i) => i.short)}
          onConvert={(convert) => changeSaving({ convert }, (i) => i.info?.fix)}
          onSilent={(silent) => changeSaving({ silent }, (i) => i.info?.sound)}
          onLanguage={speak}
          onKey={() => setKeyOpen(true)}
          onNews={() => setNews(latest())}
          onAgencies={() => setAgenciesOpen(true)}
          onClose={() => setSettingsOpen(false)}
        />
      )}
      {feedbackOpen && (
        <FeedbackDialog
          details={reportOf(
            [`Kadrigo ${version} alpha`, `AI: ${ready ? NAMES[maker].name + (maker === "local" ? ` (${chosen.model})` : "") : "not set up"}`, `Agencies: ${namesOf(agenciesOf(agencies), "and") || "none"}`],
            items,
            errors.current,
            [source, output],
          )}
          onClose={() => setFeedbackOpen(false)}
        />
      )}
      {donateOpen && <DonateDialog onClose={() => setDonateOpen(false)} />}
      {news.length > 0 && <NewsDialog news={news} onClose={() => setNews([])} />}
      {guideOpen && <Guide onLanguage={speak} onClose={closeGuide} />}
      {toCheck && (
        <CheckDialog
          name={toCheck.name}
          clip={toCheck.kind === "video"}
          company={maker === "local" ? "" : NAMES[maker].company}
          pictures={checkPictures(toCheck.info!, toCheck.kind)}
          price={roughly(checkPrice(toCheck.info!, toCheck.kind, maker, quality))}
          onClose={() => setChecking(null)}
          onTrim={() => openTrim(toCheck.id, toCheck.check?.clean ?? undefined)}
          onCheck={() => checkBrands(toCheck)}
        />
      )}
      {inQuality.length > 0 && !work && (
        <QualityDialog
          items={inQuality}
          repaired={new Map(inQuality.flatMap((i) => items.filter((made) => made.id === repaired.get(i.id) && !made.out).map((made) => [i.id, made] as const)))}
          onRepair={repair}
          onAccept={(id) => api.accept(id).then((none) => judge(id, none), (e) => setMessage({ text: String(e), error: true }))}
          onLeaveOut={leaveOut}
          onCompare={compareThese}
          onUndo={(original, made) => (leaveOut(original, false), leaveOut(made, true))}
          onShow={showFile}
          onClose={() => setJudged([])}
        />
      )}
      {toTrim && <TrimEditor item={toTrim} part={trimming?.part} onClose={() => setTrimming(null)} onTrim={(start, end, changes) => trim(toTrim, start, end, changes)} onFrame={(at, degrees) => addMade("Saving the frame", toTrim, () => api.saveFrame(toTrim.id, at, degrees, output))} />}
      {toRetouch?.kind === "video" && (
        <ClipEditor
          item={toRetouch}
          editorial={licenseOf(toRetouch, shared) === "editorial"}
          onClose={() => setRetouching(null)}
          onSave={() => addMade("Saving the clip", toRetouch, (onProgress) => api.clip.save(toRetouch.id, output, onProgress).finally(() => api.clip.close(toRetouch.id)))}
        />
      )}
      {toRetouch?.kind === "photo" && (
        <RetouchEditor
          item={toRetouch}
          editorial={licenseOf(toRetouch, shared) === "editorial"}
          onClose={() => setRetouching(null)}
          onSave={(crop) => addMade("Saving the photo", toRetouch, () => api.retouch.save(toRetouch.id, crop, output).finally(() => api.retouch.close(toRetouch.id)))}
        />
      )}
      {comparing.length > 0 && <CompareDialog items={items.filter((i) => comparing.includes(i.id))} busy={!!work} onLeaveOut={leaveOutMany} onClose={() => setComparing([])} />}
      {templatesOpen && <TemplatesDialog list={templates} onChange={changeTemplates} onClose={() => setTemplatesOpen(false)} />}
      {inView && <Viewer item={inView} onClose={() => setViewed(null)} />}
      {closing && work && <CloseDialog work={work} onLeave={async () => (await keepAll(), api.close())} onClose={() => setClosing(false)} />}
      {replacing.length > 0 && (
        <AgainDialog
          count={replacing.length}
          price={priceOf(items.filter((i) => replacing.includes(i.id)))}
          onClose={() => setReplacing([])}
          onDescribe={() => describe(replacing)}
        />
      )}
      {existing && (
        <ReplaceDialog
          found={existing.found.length}
          rest={existing.ids.length - existing.found.length}
          onClose={() => setExisting(null)}
          onReplace={() => (existing.clean ? clean : save)(existing.ids)}
          onSkip={() => (existing.clean ? clean : save)(existing.ids.filter((id) => !existing.found.includes(id)))}
        />
      )}
    </div>
  );
}

/** Where the copies go unless the user picks another folder. */
const besides = (path: string) => `${path.replace(/[\\/]+$/, "")} - tagged`;
/** Where the copies without metadata go. */
const cleaned = (path: string) => `${path.replace(/[\\/]+$/, "")} - clean`;
const nameOf = (path: string) => path.split(/[\\/]/).filter(Boolean).pop() ?? path;

function NavButton(props: { icon: IconName; label: string; title?: string; current?: boolean; disabled?: boolean; onClick: () => void }) {
  return (
    <button aria-label={props.label} title={props.title ?? props.label} aria-current={props.current ? "page" : undefined} disabled={props.disabled} onClick={props.onClick}>
      <Icon name={props.icon} /> <span>{props.label}</span>
    </button>
  );
}

function Home(props: { onPick: () => void; message: string }) {
  return (
    <section className="home">
      <h2>{t("Describe your stock photos and clips")}</h2>
      <p>{t("Kadrigo writes titles, descriptions and keywords into copies of your files.")}</p>
      <div className="zone">
        <Icon name="folder" />
        <button className="primary big" onClick={props.onPick}>{t("Choose folder")}</button>
        <p>{t("or drag it here")}</p>
        <p className="hint">{t("Photos: JPG, PNG, HEIC, TIFF, WebP, AVIF, BMP")}</p>
        <p className="hint">{t("Clips: MP4, MOV, M4V, MKV, AVI, WebM, MTS, MPG, WMV, 3GP")}</p>
      </div>
      {props.message && <p className="error" role="alert">{props.message}</p>}
    </section>
  );
}

function Section(props: { title: string; action?: React.ReactNode; children: React.ReactNode }) {
  return (
    <section className="section">
      <header>
        <h3>{props.title}</h3>
        {props.action}
      </header>
      {props.children}
    </section>
  );
}

function Folder(props: { label: string; path: string; onPick: () => void; disabled: boolean; children?: React.ReactNode }) {
  return (
    <div className="folder">
      <span className="hint">{props.label}</span>
      <span className="path" title={props.path}><bdi>{props.path}</bdi></span>
      <div className="buttons">
        {props.children}
        <button onClick={props.onPick} disabled={props.disabled}>{t("Change")}</button>
      </div>
    </div>
  );
}

function BulkKeywords(props: { title: string; disabled: boolean; onChange: (change: (text: string) => string) => void }) {
  const [text, setText] = useState("");
  const words = parseKeywords(text);
  const apply = (change: (keywords: string) => string) => {
    props.onChange(change);
    setText("");
  };
  return (
    <Section title={props.title}>
      <fieldset className="bulk" disabled={props.disabled}>
        <input aria-label={t("Keywords")} placeholder={t("boat, harbor")} value={text} onChange={(e) => setText(e.target.value)} />
        <button disabled={!words.length} onClick={() => apply((k) => addKeywords(k, words, LIMITS.keywords))}>{t("Add to all")}</button>
        <button disabled={!words.length} onClick={() => apply((k) => removeKeywords(k, words))}>{t("Remove from all")}</button>
      </fieldset>
    </Section>
  );
}

const ODD_NAMES = "{n} {n:file has|files have} a long, repeated or accented name, so agencies may not match {n:it|them} with the CSV.";
/** `done` files were described before the limit. */
const overLimit = (done: number) =>
  [...(done ? [t("{n} {n:file|files} described.", { n: done })] : []), t("Going on would exceed your monthly limit of {price}.", { price: dollars(limit()!) })].join(" ");

/** Keywords from templates come with the description. */
const withExtra = (draft: Draft, extra?: string): Draft => (extra ? { ...draft, keywords: addKeywords(draft.keywords, parseKeywords(extra), LIMITS.keywords) } : draft);

/** Ready for texts now or in a moment. */
const isWaiting = (item: Item) => !!item.info || item.status === "loading";

const stateOf = ({ label, done, total, part }: Work) =>
  part !== undefined ? `${t(label)}: ${Math.floor(part * 100)}%` : total > 0 ? t("{what}: {done} of {total}", { what: t(label), done, total }) : t(label);

function CloseDialog({ work, onLeave, onClose }: { work: Work; onLeave: () => void; onClose: () => void }) {
  const dialog = useModal();
  return (
    <dialog ref={dialog} onClose={onClose}>
      <h2>{t("Close Kadrigo now?")}</h2>
      <p>{t("Work is still in progress. {state}.", { state: stateOf(work) })}</p>
      <div className="actions">
        <button className="quiet" onClick={onLeave}>{t("Close")}</button>
        <button data-first className="primary" onClick={onClose}>{t("Keep working")}</button>
      </div>
    </dialog>
  );
}

function AgainDialog(props: { count: number; price: string; onClose: () => void; onDescribe: () => void }) {
  const dialog = useModal();
  return (
    <dialog ref={dialog} onClose={props.onClose}>
      <h2>{t("Describe {n} {n:file|files} again?", { n: props.count })}</h2>
      <p>{t("New descriptions will replace the current ones, including your edits. Estimated cost: {price}.", { price: props.price })}</p>
      <div className="actions">
        <button className="quiet" onClick={props.onClose}>{t("Cancel")}</button>
        <button
          className="primary"
          onClick={() => {
            props.onClose();
            props.onDescribe();
          }}
        >
          {t("Describe again")}
        </button>
      </div>
    </dialog>
  );
}

function ReplaceDialog(props: { found: number; rest: number; onClose: () => void; onReplace: () => void; onSkip: () => void }) {
  const dialog = useModal();
  const choose = (action: () => void) => () => {
    props.onClose();
    action();
  };
  return (
    <dialog ref={dialog} onClose={props.onClose}>
      <h2>{t("Replace {n} {n:file|files}?", { n: props.found })}</h2>
      <p>{t("The folder already has copies with the same names.")}</p>
      <div className="actions">
        <button className="quiet" onClick={props.onClose}>{t("Cancel")}</button>
        {props.rest > 0 && <button onClick={choose(props.onSkip)}>{t("Save only new")}</button>}
        <button className="primary" onClick={choose(props.onReplace)}>{t("Replace")}</button>
      </div>
    </dialog>
  );
}
