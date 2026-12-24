import { useEffect, useState } from "react";
import { agenciesOf, namesOf } from "./agencies";
import { api, type PastEntry } from "./api";

const PAGE = 40;
type Row = PastEntry & { thumb: string };

export function History({ onBack }: { onBack?: () => void }) {
  const [search, setSearch] = useState("");
  const [rows, setRows] = useState<Row[] | null>(null);
  const [more, setMore] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    let current = true;
    const timer = setTimeout(() => {
      api.history(search, PAGE, 0).then(
        (page) => {
          if (!current) return;
          setRows(page);
          setMore(page.length === PAGE);
          setError("");
        },
        (e) => current && setError(String(e)),
      );
    }, search ? 200 : 0);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [search]);

  const attempt = (action: Promise<void>) => action.catch((e) => setError(String(e)));

  async function showMore() {
    const page = await api.history(search, PAGE, rows!.length);
    setRows([...rows!, ...page]);
    setMore(page.length === PAGE);
  }

  async function remove(id: number) {
    await api.deletePast(id);
    setRows((all) => all!.filter((row) => row.id !== id));
  }

  return (
    <main>
      <section className="history-top">
        <h2>History</h2>
        <input type="search" aria-label="Search history" placeholder="Search" value={search} onChange={(e) => setSearch(e.target.value)} />
        {onBack && <button onClick={onBack}>Back to files</button>}
      </section>
      {error && <p className="error" role="alert">{error}</p>}
      {rows?.length === 0 && <p className="hint">{search ? "Nothing found." : "Files you describe will show up here."}</p>}
      <section className="list">
        {rows?.map((row) => <Past key={row.id} row={row} onRemove={() => attempt(remove(row.id))} onError={setError} />)}
      </section>
      {more && <button className="more" onClick={() => attempt(showMore())}>Show more</button>}
    </main>
  );
}

function Past({ row, onRemove, onError }: { row: Row; onRemove: () => void; onError: (text: string) => void }) {
  const day = new Date(row.updated * 1000).toLocaleDateString("en", { day: "numeric", month: "short", year: "numeric" });
  const texts = [
    ["title", row.title],
    ["description", row.dateline + row.description],
    ["keywords", row.keywords.join(", ")],
  ] as const;
  return (
    <article className="card past">
      <div className="frame"><img src={row.thumb} alt="" /></div>
      <div className="body">
        <header>
          <h3 title={row.name}>{row.name}</h3>
          <span className="hint">
            {day}
            {row.license === "editorial" && " · Editorial"}
          </span>
        </header>
        {texts.map(([name, text]) => text && <Copyable key={name} name={name} text={text} onError={onError} />)}
        {row.uploaded.length > 0 && <p className="hint">Uploaded to {namesOf(agenciesOf(row.uploaded))}</p>}
        <button className="link dim" onClick={onRemove}>Delete from history</button>
      </div>
    </article>
  );
}

function Copyable({ name, text, onError }: { name: string; text: string; onError: (text: string) => void }) {
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), 1500);
    return () => clearTimeout(timer);
  }, [copied]);
  return (
    <div className="copyable">
      <p>{text}</p>
      <button aria-label={`Copy ${name}`} onClick={() => api.copy(text).then(() => setCopied(true), (e) => onError(String(e)))}>
        {copied ? "Copied" : "Copy"}
      </button>
    </div>
  );
}
