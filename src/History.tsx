import { useEffect, useMemo, useRef, useState } from "react";
import { api, type Kind, type PastEntry } from "./api";
import { Icon } from "./Icons";
import { language, said, t } from "./language";
import { useModal } from "./modal";
import { files } from "./text";

const PAGE = 60;
export type Row = PastEntry & { thumb: string; kind: Kind; /** The folder with the original. */ folder: string };
type Counts = { photo: number; video: number };
type Props = {
  /** Grows when files are described or saved, so that the open history stays up to date. */
  changes: number;
  busy: boolean;
  onOpen: (folder: string) => void;
};

/** Everything that was ever described: a gallery by days, with the texts of the chosen file next to it. */
export function History({ changes, busy, onOpen }: Props) {
  const [search, setSearch] = useState("");
  const [kind, setKind] = useState<Kind | null>(null);
  const [rows, setRows] = useState<Row[] | null>(null);
  const [counts, setCounts] = useState<Counts>({ photo: 0, video: 0 });
  const [more, setMore] = useState(false);
  const [error, setError] = useState("");
  const [selected, setSelected] = useState<number | null>(null);
  const [ticks, setTicks] = useState<ReadonlySet<number>>(new Set());
  const [asking, setAsking] = useState<"ticked" | "all" | null>(null);
  const [again, setAgain] = useState(0);
  const last = useRef<number | null>(null);
  const end = useRef<HTMLDivElement>(null);
  const asked = useRef("");
  const rowsNow = useRef(rows);
  rowsNow.current = rows;

  useEffect(() => {
    let current = true;
    const query = JSON.stringify([search, kind]);
    // A refresh of the same list keeps everything that was already on the screen.
    const same = asked.current === query;
    const limit = same ? Math.max(PAGE, rowsNow.current?.length ?? 0) : PAGE;
    const timer = setTimeout(() => {
      Promise.all([api.history(search, kind, limit, 0), api.historyCounts(search)]).then(
        ([page, counts]) => {
          if (!current) return;
          asked.current = query;
          setRows(page);
          setCounts(counts);
          setMore(page.length === limit);
          setError("");
          if (!same) setTicks(new Set());
        },
        (e) => current && setError(String(e)),
      );
    }, same ? 800 : search ? 200 : 0);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [search, kind, changes, again]);

  // The next part comes when its place gets close to the screen.
  useEffect(() => {
    // After a new search the old list stays on the screen until the answer comes.
    if (!more || !rows || !end.current || asked.current !== JSON.stringify([search, kind])) return;
    const watch = new IntersectionObserver(([place]) => {
      if (!place.isIntersecting) return;
      watch.disconnect();
      api.history(search, kind, PAGE, rows.length).then((page) => {
        // The search may have changed in the meantime.
        if (rowsNow.current !== rows) return;
        setRows([...rows, ...page.filter((row) => !rows.some((known) => known.id === row.id))]);
        setMore(page.length === PAGE);
      }, (e) => setError(String(e)));
    }, { rootMargin: "600px" });
    watch.observe(end.current);
    return () => watch.disconnect();
  }, [rows, more, search, kind]);

  const days = useMemo(() => byDay(rows ?? []), [rows]);
  const current = rows?.find((row) => row.id === selected) ?? rows?.[0];
  const all = counts.photo + counts.video;

  function tick(id: number, range: boolean) {
    const list = rows!.map((row) => row.id);
    const [from, to] = [list.indexOf(last.current ?? id), list.indexOf(id)].sort((a, b) => a - b);
    const touched = range && from >= 0 ? list.slice(from, to + 1) : [id];
    const on = !ticks.has(id);
    last.current = id;
    setTicks((now) => {
      const next = new Set(now);
      touched.forEach((one) => (on ? next.add(one) : next.delete(one)));
      return next;
    });
  }
  function tickDay(list: Row[]) {
    const whole = list.every((row) => ticks.has(row.id));
    setTicks((now) => {
      const next = new Set(now);
      list.forEach((row) => (whole ? next.delete(row.id) : next.add(row.id)));
      return next;
    });
  }
  async function remove() {
    const everything = asking === "all";
    setAsking(null);
    try {
      await (everything ? api.clearHistory() : api.deletePast([...ticks]));
      setTicks(new Set());
      if (everything) setSearch("");
    } catch (e) {
      setError(String(e));
    }
    asked.current = "";
    setAgain((n) => n + 1);
  }

  const views: [Kind | null, string, number][] = [[null, t("All"), all], ["photo", t("Photos"), counts.photo], ["video", t("Clips"), counts.video]];
  return (
    <main className="work past-files" onKeyDown={(e) => e.key === "Escape" && !asking && setTicks(new Set())}>
      <header className="title">
        <h2>{t("History")}</h2>
        <input type="search" aria-label={t("Search history")} placeholder={t("Search")} value={search} onChange={(e) => setSearch(e.target.value)} />
        <nav className="views" aria-label={t("Show")}>
          {views.map(([name, label, count]) => (
            <button key={label} aria-pressed={kind === name} onClick={() => setKind(name)}>{label} <span className="count">{count}</span></button>
          ))}
        </nav>
        {!ticks.size && all > 0 && !search && !kind && <button className="link dim clear" disabled={busy} onClick={() => setAsking("all")}>{t("Clear history")}</button>}
      </header>

      <section className="tiles" aria-label={t("Files")}>
        {error && <p className="error" role="alert">{said(error)}</p>}
        {rows?.length === 0 && <p className="hint">{search || kind ? t("Nothing found.") : t("The files you describe will appear here.")}</p>}
        {days.map(([day, list]) => (
          <section key={day} className="day" aria-label={day}>
            <label className="tick-all">
              <input type="checkbox" checked={list.every((row) => ticks.has(row.id))} onChange={() => tickDay(list)} /> <h3>{day}</h3>
            </label>
            <div className="part">
              {list.map((row) => (
                <div key={row.id} className={`cell ${ticks.has(row.id) ? "ticked" : ""}`}>
                  <button className="tile past" aria-label={row.name} aria-pressed={current === row} title={row.name} onClick={(e) => (e.ctrlKey || e.shiftKey ? tick(row.id, e.shiftKey) : setSelected(row.id))}>
                    <span className="thumb">
                      <img src={row.thumb} alt="" />
                      {row.kind === "video" && <span className="badge"><Icon name="play" /></span>}
                    </span>
                    <span className="name">{row.title || baseOf(row.name)}</span>
                    <span className={`status ${row.saved ? "saved" : ""}`}>{row.saved && <Icon name="check" />}{row.saved ? t("Saved") : t("Not saved")}</span>
                  </button>
                  <label className="tick" title={t("Select")}>
                    <input type="checkbox" aria-label={t("Select {name}", { name: row.name })} checked={ticks.has(row.id)} onChange={(e) => tick(row.id, (e.nativeEvent as MouseEvent).shiftKey)} />
                  </label>
                </div>
              ))}
            </div>
          </section>
        ))}
        {more && <div ref={end} className="hint">{t("Loading…")}</div>}
      </section>

      {ticks.size > 0 && (
        <footer className="bar">
          <span className="state">{t("Selected: {n}", { n: ticks.size })}</span>
          <button onClick={() => setTicks(new Set())}>{t("Clear selection")}</button>
          <button className="primary" disabled={busy} onClick={() => setAsking("ticked")}>{t("Delete {n} from history", { n: ticks.size })}</button>
        </footer>
      )}

      {current && (
        <aside className="inspector" aria-label={t("Details")}>
          <Past key={current.id} row={current} busy={busy} onOpen={onOpen} onError={setError} />
        </aside>
      )}
      {asking && <DeleteDialog count={asking === "all" ? all : ticks.size} all={asking === "all"} onDelete={remove} onClose={() => setAsking(null)} />}
    </main>
  );
}

const baseOf = (path: string) => path.split(/[\\/]/).filter(Boolean).pop() ?? path;

/** `Today`, `Yesterday` or a date, each with its files. */
function byDay(rows: Row[]) {
  const midnight = new Date().setHours(0, 0, 0, 0);
  const yesterday = new Date(midnight).setDate(new Date(midnight).getDate() - 1);
  const days = new Map<string, Row[]>();
  for (const row of rows) {
    const time = row.updated * 1000;
    const day = time >= midnight ? t("Today") : time >= yesterday ? t("Yesterday") : new Date(time).toLocaleDateString(language, { day: "numeric", month: "long", year: "numeric" });
    days.set(day, [...(days.get(day) ?? []), row]);
  }
  return [...days];
}

function Past({ row, busy, onOpen, onError }: { row: Row; busy: boolean; onOpen: (folder: string) => void; onError: (text: string) => void }) {
  const description = row.dateline + row.description;
  const keywords = row.keywords.join(", ");
  const time = new Date(row.updated * 1000).toLocaleTimeString(language, { hour: "2-digit", minute: "2-digit" });
  return (
    <div className="panel past-panel">
      <img src={row.thumb} alt="" />
      <h3 title={row.name}>{baseOf(row.name)}</h3>
      <p className="hint">
        {row.kind === "photo" ? t("Photo") : t("Clip")} · {row.license === "editorial" ? t("Editorial") : t("Commercial")} · {time}
      </p>
      <Texts name={t("Title")} copy={t("Copy the title")} text={row.title} onError={onError} />
      <Texts name={t("Description")} copy={t("Copy the description")} text={description} onError={onError} />
      <Texts name={t("Keywords")} count={row.keywords.length} copy={t("Copy the keywords")} text={keywords} onError={onError}>
        <span className="words-shown">{row.keywords.map((word) => <span key={word}>{word}</span>)}</span>
      </Texts>
      <div className="past-actions">
        <CopyButton label={t("Copy everything")} name={t("Copy everything")} text={[row.title, description, keywords].filter(Boolean).join("\n\n")} onError={onError} />
        <button title={row.folder} disabled={busy || !row.folder} onClick={() => onOpen(row.folder)}><Icon name="folder" /> {t("Open its folder")}</button>
      </div>
    </div>
  );
}

function Texts({ name, count, copy, text, onError, children }: { name: string; count?: number; copy: string; text: string; onError: (text: string) => void; children?: React.ReactNode }) {
  if (!text) return null;
  return (
    <section className="past-text">
      <header>
        <span className="hint">{name}{count !== undefined && ` (${count})`}</span>
        <CopyButton label={t("Copy")} name={copy} text={text} link onError={onError} />
      </header>
      {children ?? <p>{text}</p>}
    </section>
  );
}

function CopyButton({ label, name, text, link, onError }: { label: string; name: string; text: string; link?: boolean; onError: (text: string) => void }) {
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), 1500);
    return () => clearTimeout(timer);
  }, [copied]);
  return (
    <button className={link ? "link" : ""} aria-label={name} onClick={() => api.copy(text).then(() => setCopied(true), (e) => onError(String(e)))}>
      {!link && <Icon name={copied ? "check" : "copy"} />} {copied ? t("Copied") : label}
    </button>
  );
}

function DeleteDialog({ count, all, onDelete, onClose }: { count: number; all: boolean; onDelete: () => void; onClose: () => void }) {
  const dialog = useModal();
  return (
    <dialog ref={dialog} onClose={onClose}>
      <h2>{all ? t("Clear the whole history?") : t("Delete from history?")}</h2>
      <p>{t("The descriptions of {files} will be gone for good, also from the CSV files made later.", { files: files(count) })}</p>
      <p className="hint">{t("Your originals and the saved copies stay where they are.")}</p>
      <div className="actions">
        <button data-first className="quiet" onClick={onClose}>{t("Cancel")}</button>
        <button className="primary" onClick={onDelete}>{t("Delete")}</button>
      </div>
    </dialog>
  );
}
