import { t } from "./language";
import { useModal } from "./modal";
import type { News } from "./news";
import { THANKS } from "./thanks";

/** Opens once after an update, and from the settings. */
export function NewsDialog({ news, onClose }: { news: News[]; onClose: () => void }) {
  const dialog = useModal();
  return (
    <dialog ref={dialog} className="news" onClose={onClose}>
      <h2>{t("What's new in Kadrigo {version}", { version: news[0]?.version })}</h2>
      <div>
        {news.map(({ version, changes }, i) => (
          <section key={version}>
            {i > 0 && <h3>{version}</h3>}
            <ul>{changes.map((change) => <li key={change}>{bold(change)}</li>)}</ul>
          </section>
        ))}
      </div>
      <p className="thanks">{THANKS}</p>
      <div className="actions">
        <button data-first className="primary" onClick={onClose}>{t("Got it")}</button>
      </div>
    </dialog>
  );
}

/** Text between two pairs of stars is bold. */
const bold = (text: string) => text.split("**").map((part, i) => (i % 2 ? <strong key={i}>{part}</strong> : part));
