import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { version } from "../package.json";
import { AgenciesDialog } from "./AgenciesDialog";
import { agenciesOf, chosenAgencies, namesOf, rememberAgencies, type AgencyId } from "./agencies";
import { api, pool, type AiError, type Categories, type Changes, type Entry, type Kind, type Quality, type Saving, type ScanItem, type Seen } from "./api";
import { Card } from "./Card";
import { CheckDialog } from "./CheckDialog";
import { ClipEditor } from "./ClipEditor";
import { FeedbackDialog } from "./FeedbackDialog";
import { fresh, keep, readFolders, type Folder } from "./folders";
import { Guide } from "./Guide";
import { History } from "./History";
import { BLANK, brandsOf, isBlank, licenseOf, LIMITS, prefixOf, problemOf, releaseOf, repeats, restore, toDraft, toEntry, VIEWS, viewsOf, type Draft, type Item, type View } from "./item";
import { Icon, Logo, type IconName } from "./Icons";
import { KeyDialog } from "./KeyDialog";
import { NOWHERE, type License, type Place } from "./license";
import { reportOf } from "./report";
import { RetouchEditor } from "./RetouchEditor";
import { SettingsDialog } from "./SettingsDialog";
import { alike, lookOf } from "./similar";
import { fits, limit, spend } from "./spending";
import { read } from "./stored";
import { NAMES, timesMore, type Chosen } from "./makers";
import { addKeywords, atOnce, checkPictures, checkPrice, dollars, estimate, files, parseKeywords, removeKeywords, roughly } from "./text";
import { Tile } from "./Tile";
import { TrimEditor } from "./TrimEditor";
import { Viewer } from "./Viewer";
import { useModal } from "./modal";

/** `part` from 0 to 1 is for long work on one file. */
type Work = { label: string; done: number; total: number; part?: number };

const EDIT_PAUSE = 400;

const withAgency = (list: AgencyId[] = [], agency: AgencyId, on: boolean) => [...list.filter((id) => id !== agency), ...(on ? [agency] : [])];

const stored = (name: string) => localStorage.getItem(name) ?? "";

export function App() {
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
  const [items, setItems] = useState<Item[]>([]);
  const [others, setOthers] = useState<Record<string, number>>({});
  const itemsNow = useRef(items);
  itemsNow.current = items;
  const [work, setWork] = useState<Work | null>(null);
  const [message, setMessage] = useState<{ text: string; error?: boolean; show?: number; limit?: boolean; upload?: boolean; folder?: string } | null>(null);
  const [cost, setCost] = useState(0);
  const [existing, setExisting] = useState<{ ids: number[]; found: number[]; clean?: boolean } | null>(null);
  const [guideOpen, setGuideOpen] = useState(!stored("guide"));
  const [inHistory, setInHistory] = useState(false);
  const [viewed, setViewed] = useState<number | null>(null);
  const [checking, setChecking] = useState<number | null>(null);
  const [retouching, setRetouching] = useState<number | null>(null);
  const [trimming, setTrimming] = useState<{ id: number; part?: [number, number] } | null>(null);
  /** For each file, the others that look almost the same. */
  const [alikes, setAlikes] = useState<Record<number, number[]>>({});
  const looks = useRef(new Map<number, Float32Array>());
  /** The shown part of the list. A file stays there until the next click, also when it no longer belongs. */
  const [view, setView] = useState<{ name: View; ids: Set<number> } | null>(null);
  /** The file on the right, and whether the panel shows it or the settings of the whole folder. */
  const [selected, setSelected] = useState<number | null>(null);
  const [tab, setTab] = useState<"file" | "folder">("folder");
  const tabNow = useRef(tab);
  tabNow.current = tab;
  const grid = useRef<HTMLElement>(null);
  const [againOpen, setAgainOpen] = useState(false);
  const [categories, setCategories] = useState<Categories>({ adobe: [], photo: [], video: [] });
  const stop = useRef(false);

  const [folders, setFolders] = useState<Folder[]>([]);
  const foldersNow = useRef(folders);
  /** The folder on the screen, once its files are known. Before that there is nothing to keep. */
  const [opened, setOpened] = useState("");
  const positions = useRef(new Map<string, { name?: string; scroll: number }>());
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [feedbackOpen, setFeedbackOpen] = useState(false);
  /** Everything that went wrong since the app was opened, for a bug report. */
  const errors = useRef<string[]>([]);
  useEffect(() => {
    if (message?.error) errors.current.push(message.text);
  }, [message]);

  useEffect(() => {
    chooseAi(chosen);
    api.categories().then(setCategories);
    readFolders().then(changeFolders, (e) => setMessage({ text: String(e), error: true }));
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

  const update = useCallback((id: number, change: Partial<Item>) => {
    setItems((all) => all.map((item) => (item.id === id ? { ...item, ...change } : item)));
  }, []);

  async function compare(id: number, thumb: string) {
    const here = looks.current;
    const look = await lookOf(thumb).catch(() => null);
    // Another folder may be open by now.
    if (!look || here !== looks.current) return;
    const same = [...looks.current].filter(([, other]) => alike(look, other)).map(([other]) => other);
    looks.current.set(id, look);
    if (same.length) setAlikes((all) => ({ ...all, ...Object.fromEntries(same.map((other) => [other, [...(all[other] ?? []), id]])), [id]: same }));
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
  async function run(label: string, ids: number[], parallel: number, one: (id: number) => Promise<void>) {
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

  async function load(folder: Folder) {
    const from = folder.path;
    const to = folder.output || besides(from);
    const kept = { ...shared, license: folder.license, place: folder.place };
    known.current.clear();
    looks.current = new Map();
    const before = positions.current.get(from);
    setAlikes({});
    setView(null);
    setSelected(null);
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
        setMessage({ text: "No photos or clips that Kadrigo can open in this folder.", error: true });
        return;
      }
      const written: number[] = [];
      /** A file with its preview and the texts it already has. */
      const complete = (file: ScanItem, seen: Seen): Partial<Item> => {
        const { past } = file;
        const texts = past ? null : seen.info.texts;
        if (!past && !texts) return { ...seen, status: "ready" };
        if (texts) written.push(file.id);
        const item: Partial<Item> = past
          ? { ...seen, ...restore(past), status: past.saved ? "saved" : "described" }
          : { ...seen, draft: toDraft({ ...texts!, adobe: null, shutterstock: [] }), status: "described" };
        if (!item.draft) item.status = "ready";
        known.current.set(file.id, JSON.stringify(toEntry(item as Item, kept)));
        return item;
      };
      const list = found.map((file): Item => {
        const { past: _, seen, ...rest } = file;
        return { ...rest, status: "loading", out: folder.out.includes(file.name), note: folder.notes[file.name], ...(seen && complete(file, seen)) };
      });
      setItems(list);
      const last = before && list.find((item) => item.name === before.name);
      if (last) select(last.id);
      if (before) requestAnimationFrame(() => grid.current?.scrollTo(0, before.scroll));
      const fresh = found.filter((file) => !file.seen);
      const compared = pool(list.filter((item) => item.thumb), 4, (item) => compare(item.id, item.thumb!), () => here !== looks.current);
      if (fresh.length) {
        const byId = new Map(fresh.map((file) => [file.id, file]));
        await run("Preparing previews", [...byId.keys()], 2, async (id) => {
          try {
            const seen = await api.preview(id);
            await compare(id, seen.thumb);
            update(id, complete(byId.get(id)!, seen));
          } catch (e) {
            update(id, { status: "error", error: String(e) });
          }
        });
      } else setWork(null);
      void compared;
      if (written.length) setMessage({ text: `${files(written.length)} already had texts inside.`, show: Math.min(...written) });
      // Files skipped by Stop come back after Reload.
      if (fresh.length && stop.current) {
        setItems((all) => all.filter((item) => item.status !== "loading"));
        setMessage({ text: "Stopped. Files without a preview are not on the list." });
      }
      setOpened(from);
    } catch (e) {
      setWork(null);
      setMessage({ text: String(e), error: true });
    }
  }

  async function pickSource() {
    const picked = await api.pickFolder("Folder with originals", source);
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
    if (opened) positions.current.set(opened, { name, scroll: grid.current?.scrollTop ?? 0 });
  }

  const openPage = (page: Parameters<typeof api.openPage>[0]) => api.openPage(page).catch((e) => setMessage({ text: String(e), error: true }));

  function closeGuide() {
    localStorage.setItem("guide", "seen");
    setGuideOpen(false);
  }

  async function pickOutput() {
    const picked = await api.pickFolder("Folder for finished files", output);
    if (!picked) return;
    setOutput(picked);
    // The copies were saved somewhere else, so the new folder needs its own.
    if (picked !== output) setItems((all) => all.map((i) => (i.status === "saved" ? { ...i, status: "described" } : i)));
  }

  function pay(price: number) {
    setCost((c) => c + price);
    spend(price);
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
      const { kind } = byId.get(id)!;
      if (many && first[kind]) {
        await first[kind];
        if (stop.current) return;
      }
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
        update(id, { status: "described", brands: item.brands, person, draft: toDraft({ ...result.meta, adobe: result.adobe, shutterstock: result.shutterstock }) });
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
    else if (limited) setMessage({ text: `${done ? `${files(done)} described. The rest` : "This"} would go over your limit of $${limit()} a month.`, error: true, limit: true });
    else if (failed) setMessage({ text: `Could not describe ${files(failed)}.`, error: true });
    else if (stop.current) setMessage({ text: "Stopped." });
    else if (risky.length) {
      const text = `${files(ids.length)} described, ${risky.length} with a brand, a text or a person.`;
      setMessage({ text, show: ids.find((id) => risky.includes(id)) });
    } else setMessage({ text: `${files(ids.length)} described. Check the text, then save.` });
    // The next thing to do is to read what came back.
    if (done && tabNow.current === "folder") select(ids.find((id) => risky.includes(id)) ?? ids[0]);
  }

  /** Adds a file made by the app right after the one it was made from. */
  async function addMade(label: string, from: Item, make: (onProgress: (part: number) => void) => Promise<ScanItem>) {
    let added: Item | undefined;
    let failed = "";
    await run(label, [from.id], 1, async () => {
      try {
        const { past: _, ...made } = await make((part) => setWork((w) => w && { ...w, part }));
        added = { ...made, status: "loading", license: from.license, place: from.place, note: from.note, origin: from.name };
        setItems((all) => all.flatMap((i) => (i.id === from.id ? [i, added!] : [i])));
        setView((now) => now && { ...now, ids: new Set([...now.ids, made.id]) });
        const seen = await api.preview(made.id);
        await compare(made.id, seen.thumb);
        update(made.id, { ...seen, status: "ready" });
        showFile(made.id);
      } catch (e) {
        failed = String(e);
        if (added) update(added.id, { status: "error", error: failed });
      }
    });
    if (!added && stop.current) setMessage({ text: "Stopped. Nothing was saved." });
    else setMessage(failed ? { text: failed, error: true } : { text: `Saved ${added!.name}.`, show: added!.id });
  }

  function trim(item: Item, start: number, end: number, changes: Changes) {
    // The AI sees only single frames, so it could not know.
    const from = changes.slower > 1 ? { ...item, note: [item.note, "slow motion"].filter(Boolean).join(", ") } : item;
    return addMade(changes.steady ? "Steadying" : changes.degrees ? "Straightening" : "Trimming", from, (onProgress) => api.trim(item.id, start, end, changes, output, onProgress));
  }

  /** The folder with finished files gets the CSV files of the new choice right away. */
  function changeAgencies(chosen: AgencyId[]) {
    setAgencies(chosen);
    rememberAgencies(chosen);
    if (saved) api.writeCsv(output, chosen).catch((e) => setMessage({ text: String(e), error: true }));
  }

  /** Copies that the option changes have to be saved again. */
  function changeSaving(change: Partial<Saving>, touches: (item: Item) => unknown) {
    setSaving((now) => ({ ...now, ...change }));
    setItems((all) => all.map((i) => (touches(i) && i.status === "saved" ? { ...i, status: "described" } : i)));
  }

  async function checkBrands({ id, info, kind }: Item) {
    if (!fits(checkPrice(info!, kind, maker, quality))) {
      setMessage({ text: `This check would go over your limit of $${limit()} a month.`, error: true, limit: true });
      return;
    }
    await run("Checking for brands", [id], 1, async () => {
      try {
        const { cost: price, ...found } = await api.checkBrands(id, chosen, quality);
        pay(price);
        update(id, found);
        const count = found.brands.length;
        const text = count === 0 ? "No brands found." : count === 1 ? "Found 1 brand or text." : `Found ${count} brands or texts.`;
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
    setItems((all) => all.map((item) => (item.info && !item.draft && !item.out ? { ...item, draft: BLANK, status: "ready", error: undefined } : item)));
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
      update(id, { status: "saving", error: undefined });
      try {
        const item = byId.get(id)!;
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
    if (failed) setMessage({ text: `Could not save ${files(failed)}.`, error: true });
    else if (stopped) setMessage({ text: "Stopped." });
    else if (long) setMessage({ text: `${files(ids.length)} saved. ${files(long)} with a long, repeated or accented name: agencies may not match ${long === 1 ? "it" : "them"} with the CSV.` });
    else {
      const empty = agencies.includes("shutterstock") && ids.some((id) => byId.get(id)!.kind === "video");
      const csv = agenciesOf(agencies).some((agency) => agency.csv) ? ", with CSV files" : "";
      setMessage({ text: `${files(ids.length)} saved${csv}.${empty ? " Clips at Shutterstock need the CSV." : ""}`, upload: true });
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
        ...(short ? [`${files(short)} with a long, repeated or accented name: agencies may not match ${short === 1 ? "it" : "them"} with the CSV.`] : []),
        ...(convert ? [`${files(convert)} in a format that agencies may not take. Save makes a converted copy.`] : []),
      ];
      setMessage({ text: [`CSV for ${files(texts.length)} saved next to the originals.`, ...notes].join(" "), folder: source });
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
    if (failed) setMessage({ text: `Could not remove metadata from ${files(failed)}.`, error: true, folder: done ? cleaned(source) : undefined });
    else setMessage({ text: `${stop.current ? "Stopped. " : ""}${files(done)} without metadata saved in “${nameOf(cleaned(source))}”.`, folder: cleaned(source) });
  }
  const cleanOne = useRef(askClean);
  cleanOne.current = askClean;
  const removeMetadata = useCallback((id: number) => void cleanOne.current([id]), []);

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
  function changeKeywords(change: (text: string) => string) {
    let changed = 0;
    const next = items.map((item) => {
      if (!item.draft || isBlank(item.draft) || item.out) return item;
      const keywords = change(item.draft.keywords);
      if (keywords === parseKeywords(item.draft.keywords).join(", ")) return item;
      changed += 1;
      return { ...item, draft: { ...item.draft, keywords }, status: "described" as const, error: undefined };
    });
    setItems(next);
    setMessage({ text: changed ? `Keywords changed in ${files(changed)}.` : "No keywords to change." });
  }
  const describeOne = useRef(describe);
  describeOne.current = describe;
  const copyTexts = useCallback((id: number) => {
    setItems((all) => {
      const from = all.find((i) => i.name === all.find((item) => item.id === id)?.origin);
      return from?.draft ? all.map((i) => (i.id === id ? { ...i, draft: { ...from.draft! }, person: from.person, status: "described" } : i)) : all;
    });
    setMessage({ text: "Copied. Check that the text still fits.", show: id });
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
  function showFile(id: number) {
    flushSync(() => {
      if (view && !view.ids.has(id)) setView(null);
      select(id);
    });
    document.getElementById(`file-${id}`)?.scrollIntoView({ block: "center" });
  }
  /** The user tells what was sent where, because agencies do not. */
  const setUploaded = useCallback((ids: number[], agency: AgencyId, on: boolean) => {
    setItems((all) => all.map((item) => (ids.includes(item.id) ? { ...item, uploaded: withAgency(item.uploaded, agency, on) } : item)));
    const files = itemsNow.current.filter((item) => ids.includes(item.id));
    Promise.all(files.map((item) => api.setUploaded(item.id, withAgency(item.uploaded, agency, on)))).catch((e) => setMessage({ text: String(e), error: true }));
  }, []);
  const openTrim = useCallback((id: number, part?: [number, number]) => setTrimming({ id, part }), []);
  const again = useCallback((id: number) => void describeOne.current([id]), []);

  // Empty fields opened for typing can still go to the AI.
  const used = useMemo(() => items.filter((i) => !i.out), [items]);
  const fixable = [
    ...(used.some((i) => i.kind === "photo" && i.info?.fix && !i.info.fix.must) ? ["JPG in sRGB"] : []),
    ...(used.some((i) => i.kind === "video" && i.info?.fix && !i.info.fix.must) ? ["H.264"] : []),
  ];
  const warnings = useMemo(() => repeats(used, alikes), [used, alikes]);
  const waiting = used.filter((i) => i.info && (!i.draft || isBlank(i.draft)));
  const untouched = waiting.filter((i) => !i.draft);
  const unsaved = used.filter((i) => i.draft && !problemOf(i, shared) && i.status !== "saved");
  const failed = items.find((i) => i.status === "error");
  const toCheck = items.find((i) => i.id === checking);
  const toRetouch = items.find((i) => i.id === retouching);
  const toTrim = items.find((i) => i.id === trimming?.id);
  const inView = items.find((i) => i.id === viewed);
  const current = items.find((i) => i.id === selected);
  const listed = items.filter((item) => !view || view.ids.has(item.id));
  const show = message?.error ? failed?.id : message?.show;
  const parts = useMemo(() => {
    const parts = new Map<View, number[]>(VIEWS.map((name) => [name, []]));
    for (const item of items) for (const name of viewsOf(item, shared, saving.convert, warnings.get(item.id))) parts.get(name)!.push(item.id);
    return parts;
  }, [items, shared, saving.convert, warnings]);
  const toLookAt = useMemo(() => new Set(parts.get("To check")), [parts]);
  const described = new Set(items.filter((i) => i.draft && !isBlank(i.draft)).map((i) => i.name));
  const texts = used.filter((i) => i.info && i.draft && !isBlank(i.draft));
  const complete = texts.filter((i) => !problemOf(i, shared));
  const finished = used.filter((i) => i.status === "saved");
  const saved = finished.length > 0;
  const ids = (list: Item[]) => list.map((i) => i.id);

  function step(by: number) {
    const next = listed[listed.findIndex((i) => i.id === selected) + by];
    if (!next) return;
    select(next.id);
    document.getElementById(`file-${next.id}`)?.scrollIntoView({ block: "nearest" });
  }
  /** Arrows move between the pictures, Page Up and Page Down also work while typing. */
  function onKeys(e: React.KeyboardEvent) {
    const inGrid = grid.current?.contains(e.target as Node);
    const tiles = [...(grid.current?.children ?? [])] as HTMLElement[];
    const row = tiles.filter((tile) => tile.offsetTop === tiles[0].offsetTop).length;
    const by = { PageUp: -1, PageDown: 1, ...(inGrid && { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -row, ArrowDown: row }) }[e.key];
    if (!by) return;
    e.preventDefault();
    flushSync(() => step(by));
    if (inGrid) grid.current?.querySelector<HTMLElement>("[aria-pressed=true]")?.focus();
  }

  const folderPanel = (
    <div className="panel">
      <Section title="Folders">
        <Folder label="Originals" path={source} onPick={pickSource} disabled={!!work}>
          <button disabled={!!work} onClick={() => openSource(source)}>Reload</button>
        </Folder>
        {Object.keys(others).length > 0 && (
          <p className="hint">
            Not on the list: {Object.entries(others).map(([type, count]) => `${count} ${type}`).join(", ")}
          </p>
        )}
        <Folder label="Save copies to" path={output} onPick={pickOutput} disabled={!!work} />
      </Section>

      {items.length > 0 && (
        <Section title="License">
          <fieldset className="segments" disabled={!!work} aria-label="License">
            <label>
              <input type="radio" checked={license === "commercial"} onChange={() => setAll({ license: "commercial" })} /> Commercial
            </label>
            <label>
              <input type="radio" checked={license === "editorial"} onChange={() => setAll({ license: "editorial" })} /> Editorial
            </label>
          </fieldset>
          {license === "editorial" && (
            <fieldset className="place" disabled={!!work}>
              <input aria-label="City for all files" placeholder="City" value={place.city} onChange={(e) => setAll({ place: { city: e.target.value } })} />
              <input aria-label="Country for all files" placeholder="Country" value={place.country} onChange={(e) => setAll({ place: { country: e.target.value } })} />
              <input aria-label="Date for all files" title="Leave empty to use the date from each file" type="date" value={place.date} onChange={(e) => setAll({ place: { date: e.target.value } })} />
            </fieldset>
          )}
        </Section>
      )}

      {items.length > 0 && ready && (
        <Section title="AI">
          <label className="field">
            <span>
              Notes for the AI <span className="hint">optional, any language</span>
            </span>
            <textarea rows={3} placeholder="Baltic Sea near Łeba, September, drone" value={note} onChange={(e) => setNote(e.target.value)} />
          </label>
          {maker === "local" ? (
            <p className="hint">{chosen.model} on this computer, free</p>
          ) : (
            <fieldset className="segments" disabled={!!work} aria-label="Quality">
              <label>
                <input type="radio" checked={quality === "fast"} onChange={() => setQuality("fast")} /> Fast
              </label>
              <label>
                <input type="radio" checked={quality === "precise"} onChange={() => setQuality("precise")} /> Precise
                <span className="hint">{timesMore(maker)}× the price</span>
              </label>
            </fieldset>
          )}
        </Section>
      )}

      {texts.length > 1 && <BulkKeywords disabled={!!work} onChange={changeKeywords} />}

      {finished.length > 1 && agencies.length > 0 && (
        <Section title="Uploaded to">
          <fieldset className="uploaded all" disabled={!!work}>
            {agenciesOf(agencies).map((agency) => (
              <UploadedTo
                key={agency.id}
                name={namesOf([agency])}
                sent={finished.filter((i) => i.uploaded?.includes(agency.id)).length}
                all={finished.length}
                onChange={(on) => setUploaded(ids(finished), agency.id, on)}
              />
            ))}
          </fieldset>
        </Section>
      )}

      <Section title="Agencies" action={<button className="link" disabled={!!work} onClick={() => setAgenciesOpen(true)}>Change</button>}>
        <p className={agencies.length ? "" : "hint"}>{namesOf(agenciesOf(agencies)) || "None chosen"}</p>
      </Section>

      {(items.some((i) => i.short) || fixable.length > 0 || used.some((i) => i.info?.sound)) && (
        <Section title="Copies">
          {items.some((i) => i.short) && (
            <label className="switch">
              <span>Simple names for copies <span className="hint">up to 30 characters, no accents</span></span>
              <input type="checkbox" checked={saving.short} disabled={!!work} onChange={(e) => changeSaving({ short: e.target.checked }, (i) => i.short)} />
            </label>
          )}
          {fixable.length > 0 && (
            <label className="switch">
              <span>Convert copies to {fixable.join(" and ")} <span className="hint">formats that agencies take</span></span>
              <input type="checkbox" checked={saving.convert} disabled={!!work} onChange={(e) => changeSaving({ convert: e.target.checked }, (i) => i.info?.fix)} />
            </label>
          )}
          {used.some((i) => i.info?.sound) && (
            <label className="switch">
              <span>Save clips without sound <span className="hint">Shutterstock takes sound only if it adds something</span></span>
              <input type="checkbox" checked={saving.silent} disabled={!!work} onChange={(e) => changeSaving({ silent: e.target.checked }, (i) => i.info?.sound)} />
            </label>
          )}
        </Section>
      )}

      {used.length > 0 && (
        <Section title="Metadata">
          <p className="hint">Makes copies without any texts, camera, date and place. The originals stay as they are.</p>
          <button disabled={!!work} onClick={() => askClean(ids(used))}>Remove from {files(used.length)}</button>
        </Section>
      )}
    </div>
  );

  return (
    <div className="shell">
      <aside className="side">
        <header>
          <h1><Logo /> <span>Kadrigo</span></h1>
          <button className="donate" aria-label="Donate" title="Kadrigo is free. If it helps you, you can support it." onClick={() => openPage("donate")}>
            <Icon name="heart" /> <span>Donate</span>
          </button>
        </header>
        <nav aria-label="Main">
          <NavButton icon="home" label="Home" current={!source && !inHistory} disabled={!!work} onClick={goHome} />
          <NavButton icon="history" label="History" current={inHistory} onClick={() => (flush(), setInHistory(true))} />
        </nav>
        <nav aria-label="Folders" className="folders">
          {folders.some((folder) => folder.shown) && <h3>Folders</h3>}
          {folders.filter((folder) => folder.shown).map((folder) => {
            const here = folder.path === source;
            const unsaved = folder.unsaved ? `${files(folder.unsaved)} not saved yet` : "";
            return (
              <div key={folder.path}>
                <button aria-label={folder.path} title={[folder.path, unsaved].filter(Boolean).join("\n")} aria-current={here && !inHistory ? "page" : undefined} disabled={!!work && !here} onClick={() => (here ? setInHistory(false) : openSource(folder.path))}>
                  <Icon name="folder" /> <i>{nameOf(folder.path).slice(0, 2)}</i> <span>{nameOf(folder.path)}</span>
                  {unsaved && <b aria-label={unsaved}>{folder.unsaved}</b>}
                </button>
                <button className="remove" aria-label={`Remove ${folder.path} from the list`} title="Remove from the list. The files and their texts stay." disabled={!!work} onClick={() => removeFolder(folder)}><Icon name="close" /></button>
              </div>
            );
          })}
        </nav>
        <nav aria-label="App">
          <NavButton icon="agency" label="Agencies" disabled={!!work} onClick={() => setAgenciesOpen(true)} />
          {!ready && <NavButton icon="key" label="Set up AI" onClick={() => setKeyOpen(true)} />}
          <NavButton icon="guide" label="Guide" onClick={() => setGuideOpen(true)} />
          <NavButton icon="talk" label="Feedback" onClick={() => setFeedbackOpen(true)} />
          <NavButton icon="settings" label="Settings" onClick={() => setSettingsOpen(true)} />
          <span className="hint version">{version} beta</span>
        </nav>
      </aside>

      {inHistory && <History />}
      {!source && (
        <main className="landing" hidden={inHistory}>
          <Home onPick={pickSource} message={message?.error ? message.text : ""} />
        </main>
      )}
      {source && (
        <main className="work" hidden={inHistory} onKeyDown={onKeys}>
          <header className="title">
            <h2 title={source}>{nameOf(source)}</h2>
            {items.length > 1 && (
              <nav className="views" aria-label="Show">
                {VIEWS.filter((name) => parts.get(name)!.length || name === "All").map((name) => (
                  <button
                    key={name}
                    aria-pressed={name === (view?.name ?? "All")}
                    onClick={() => setView(name === "All" ? null : { name, ids: new Set(parts.get(name)) })}
                  >
                    {name} <span className="count">{parts.get(name)!.length}</span>
                  </button>
                ))}
              </nav>
            )}
          </header>

          <section className="tiles" aria-label="Files" ref={grid}>
            {listed.map((item) => (
              <Tile key={item.id} item={item} current={tab === "file" && item.id === selected} check={toLookAt.has(item.id)} onSelect={select} onView={setViewed} />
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
                    <span className={message.error ? "error" : ""}>{message.text}</span>
                    {show !== undefined && (
                      <button className="link" onClick={() => showFile(show)}>
                        Show
                      </button>
                    )}
                    {message.folder && <button className="link" onClick={() => api.openFolder(message.folder!).catch((e) => setMessage({ text: String(e), error: true }))}>Open folder</button>}
                    {message.upload && agencies.length > 0 && (
                      <span className="upload">
                        Upload to{" "}
                        {agenciesOf(agencies).map((agency) => (
                          <button key={agency.id} className="link" onClick={() => openPage({ upload: agency.id })}>{namesOf([agency])}</button>
                        ))}
                      </span>
                    )}
                    {message.limit && <button className="link" onClick={() => setKeyOpen(true)}>Change the limit</button>}
                  </>
                ) : (
                  <span>
                    {files(used.length)}
                    {waiting.length > 0 && ready && maker !== "local" && `, ${roughly(estimate(waiting.map((i) => i.kind), maker, quality))} with AI`}
                  </span>
                )}
                {cost > 0 && <span className="hint">AI: {dollars(cost)}</span>}
              </div>
              {work ? (
                work.total > 0 && <button onClick={stopWork}>Stop</button>
              ) : (
                <>
                  {saved && <button onClick={() => api.openFolder(output).catch((e) => setMessage({ text: String(e), error: true }))}>Open folder</button>}
                  {ready && !waiting.length && texts.length > 1 && <button onClick={() => setAgainOpen(true)}>Describe all again</button>}
                  {untouched.length > 0 && <button onClick={writeMyself}>Write myself</button>}
                  {waiting.length > 0 && (
                    <button
                      className={untouched.length ? "primary" : ""}
                      onClick={() => (ready ? describe(ids(waiting)) : setKeyOpen(true))}
                    >
                      {ready ? `Describe ${files(waiting.length)} with AI` : "Use AI"}
                    </button>
                  )}
                  {complete.length > 0 && agenciesOf(agencies).some((agency) => agency.csv) && (
                    <button title="Saves only the CSV files, next to the originals. No copies are made" onClick={saveCsv}>CSV only</button>
                  )}
                  {unsaved.length > 0 && (
                    <button className={untouched.length ? "" : "primary"} onClick={() => askSave(ids(unsaved))}>Save {files(unsaved.length)}</button>
                  )}
                  {saved && !waiting.length && !unsaved.length && (
                    <button className="primary" onClick={goHome}>Tag another folder</button>
                  )}
                </>
              )}
            </footer>
          )}

          {items.length > 0 && (
            <aside className="inspector" aria-label="Details">
              <div className="tabs" role="tablist">
                <button role="tab" aria-selected={tab === "file"} onClick={() => (current ? setTab("file") : listed[0] && select(listed[0].id))}>File</button>
                <button role="tab" aria-selected={tab === "folder"} onClick={() => setTab("folder")}>Whole folder</button>
              </div>
              {tab === "file" && current ? (
                <Card key={current.id} item={current} at={listed.indexOf(current)} of={listed.length} onStep={step} shared={shared} saving={saving} categories={categories} ready={ready} canCheck={ready && maker !== "local"} busy={!!work} onEdit={edit} onSet={set} onNote={setAbout} onHideBrands={hideBrands} onHidePerson={hidePerson} onDescribe={again} onView={setViewed} onCopy={described.has(current.origin ?? "") ? copyTexts : undefined} onTrim={openTrim} onRetouch={setRetouching} onCheck={setChecking} onClean={removeMetadata} onLeaveOut={leaveOut} onUploaded={setUploaded} warning={warnings.get(current.id) ?? ""} />
              ) : folderPanel}
            </aside>
          )}
        </main>
      )}

      {dragged && <div className="drop">Drop to open this folder</div>}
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
          onKey={() => setKeyOpen(true)}
          onAgencies={() => setAgenciesOpen(true)}
          onClose={() => setSettingsOpen(false)}
        />
      )}
      {feedbackOpen && (
        <FeedbackDialog
          details={reportOf(
            [`Kadrigo ${version} beta`, `AI: ${ready ? NAMES[maker].name + (maker === "local" ? ` (${chosen.model})` : "") : "not set up"}`, `Agencies: ${namesOf(agenciesOf(agencies)) || "none"}`],
            items,
            errors.current,
            [source, output],
          )}
          onClose={() => setFeedbackOpen(false)}
        />
      )}
      {guideOpen && <Guide onClose={closeGuide} />}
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
      {inView && <Viewer item={inView} onClose={() => setViewed(null)} />}
      {closing && work && <CloseDialog work={work} onLeave={async () => (await keepAll(), api.close())} onClose={() => setClosing(false)} />}
      {againOpen && (
        <AgainDialog
          count={texts.length}
          price={maker === "local" ? "nothing" : dollars(estimate(texts.map((i) => i.kind), maker, quality))}
          onClose={() => setAgainOpen(false)}
          onDescribe={() => describe(ids(texts))}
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
      <h2>Tag your stock photos and clips</h2>
      <p>Titles, descriptions and keywords, saved inside copies of your files.</p>
      <div className="zone">
        <Icon name="folder" />
        <button className="primary big" onClick={props.onPick}>Choose folder</button>
        <p>or drag it here</p>
        <p className="hint">Photos: JPG, PNG, HEIC, TIFF, WebP, AVIF, BMP</p>
        <p className="hint">Clips: MP4, MOV, M4V, MKV, AVI, WebM, MTS, MPG, WMV, 3GP</p>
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
        <button onClick={props.onPick} disabled={props.disabled}>Change</button>
      </div>
    </div>
  );
}

function BulkKeywords(props: { disabled: boolean; onChange: (change: (text: string) => string) => void }) {
  const [text, setText] = useState("");
  const words = parseKeywords(text);
  const apply = (change: (keywords: string) => string) => {
    props.onChange(change);
    setText("");
  };
  return (
    <Section title="Keywords in all files">
      <fieldset className="bulk" disabled={props.disabled}>
        <input aria-label="Keywords" placeholder="boat, harbor" value={text} onChange={(e) => setText(e.target.value)} />
        <button disabled={!words.length} onClick={() => apply((k) => addKeywords(k, words, LIMITS.keywords))}>Add to all</button>
        <button disabled={!words.length} onClick={() => apply((k) => removeKeywords(k, words))}>Remove from all</button>
      </fieldset>
    </Section>
  );
}

/** One box for all the saved files. It has a dash when only some of them were sent. */
function UploadedTo({ name, sent, all, onChange }: { name: string; sent: number; all: number; onChange: (on: boolean) => void }) {
  const box = useRef<HTMLInputElement>(null);
  const some = sent > 0 && sent < all;
  useEffect(() => void (box.current!.indeterminate = some), [some]);
  return (
    <label>
      <input ref={box} type="checkbox" checked={sent === all} onChange={() => onChange(sent < all)} /> {name}
      <span className="hint">{sent} of {all}</span>
    </label>
  );
}

const stateOf = ({ label, done, total, part }: Work) =>
  part !== undefined ? `${label}: ${Math.floor(part * 100)}%` : total > 0 ? `${label}: ${done} of ${total}` : label;

function CloseDialog({ work, onLeave, onClose }: { work: Work; onLeave: () => void; onClose: () => void }) {
  const dialog = useModal();
  return (
    <dialog ref={dialog} onClose={onClose}>
      <h2>Close Kadrigo now?</h2>
      <p>It is not done yet. {stateOf(work)}.</p>
      <div className="actions">
        <button className="quiet" onClick={onLeave}>Close</button>
        <button data-first className="primary" onClick={onClose}>Keep working</button>
      </div>
    </dialog>
  );
}

function AgainDialog(props: { count: number; price: string; onClose: () => void; onDescribe: () => void }) {
  const dialog = useModal();
  return (
    <dialog ref={dialog} onClose={props.onClose}>
      <h2>Describe {files(props.count)} again?</h2>
      <p>New texts replace the current ones, including your edits. Estimated cost: {props.price}.</p>
      <div className="actions">
        <button className="quiet" onClick={props.onClose}>Cancel</button>
        <button
          className="primary"
          onClick={() => {
            props.onClose();
            props.onDescribe();
          }}
        >
          Describe again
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
      <h2>Replace {files(props.found)}?</h2>
      <p>The folder already has copies with the same names.</p>
      <div className="actions">
        <button className="quiet" onClick={props.onClose}>Cancel</button>
        {props.rest > 0 && <button onClick={choose(props.onSkip)}>Save only new</button>}
        <button className="primary" onClick={choose(props.onReplace)}>Replace</button>
      </div>
    </dialog>
  );
}
