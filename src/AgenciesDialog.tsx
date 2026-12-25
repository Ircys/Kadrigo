import { AGENCIES, rulesOf, type Agency, type AgencyId } from "./agencies";
import { api } from "./api";
import { useModal } from "./modal";

type Props = { chosen: AgencyId[]; onChange: (chosen: AgencyId[]) => void; onClose: () => void };

export function AgenciesDialog({ chosen, onChange, onClose }: Props) {
  const dialog = useModal();
  const toggle = (id: AgencyId) =>
    onChange(AGENCIES.map((agency) => agency.id).filter((other) => (other === id ? !chosen.includes(id) : chosen.includes(other))));

  return (
    <dialog ref={dialog} className="agencies" onClose={onClose}>
      <h2>Agencies</h2>
      <p>Tick the ones you sell on.</p>
      <ul>
        {AGENCIES.map((agency) => (
          <li key={agency.id}>
            <input type="checkbox" id={`agency-${agency.id}`} checked={chosen.includes(agency.id)} onChange={() => toggle(agency.id)} />
            <label htmlFor={`agency-${agency.id}`}>{agency.name}</label>
            <Rules agency={agency} />
          </li>
        ))}
      </ul>
      <p className="hint">Rules checked in December 2026. Agencies change them, so look at their pages too.</p>
      <div className="actions">
        <button data-first className="primary" onClick={onClose}>Done</button>
      </div>
    </dialog>
  );
}

function Rules({ agency }: { agency: Agency }) {
  return (
    <details>
      <summary aria-label={`Rules of ${agency.name}`}>Rules</summary>
      <dl>
        {rulesOf(agency).map(([name, text]) => (
          <div key={name}>
            <dt>{name}</dt>
            <dd>{text}</dd>
          </div>
        ))}
      </dl>
      <ul>
        {agency.notes.map((note) => <li key={note}>{note}</li>)}
      </ul>
      <p>
        <button className="link" onClick={() => api.openPage({ rules: agency.id })}>Rules on its page</button>{" "}
        <button className="link" onClick={() => api.openPage({ upload: agency.id })}>Agency website</button>
      </p>
    </details>
  );
}
