import { useEffect, useRef } from "react";

type Props = { name: string; company: string; clip: boolean; pictures: number; price: string; onClose: () => void; onTrim: () => void; onCheck: () => void };

/** Says what the check costs, and who gets paid, before it starts. */
export function CheckDialog({ name, company, clip, pictures, price, onClose, onTrim, onCheck }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current?.showModal(), []);
  const leave = (then: () => void) => () => {
    onClose();
    then();
  };
  return (
    <dialog ref={dialog} onClose={onClose}>
      <h2>Check {name} for brands?</h2>
      <p>
        The AI will look at {pictures} large {clip ? "frames of this clip" : "parts of this photo"}. {company} charges your own API account for it,
        here {price}. Kadrigo gets nothing from it.
      </p>
      {clip && (
        <p>Do you already know which part has no logos? Trim the clip to it first. A shorter clip costs less to check.</p>
      )}
      <p className="hint">The check looks for brands and readable texts. It does not look for faces.</p>
      <div className="actions">
        <button className="quiet" onClick={onClose}>Cancel</button>
        {clip && <button onClick={leave(onTrim)}>Trim first</button>}
        <button autoFocus className="primary" onClick={leave(onCheck)}>Check</button>
      </div>
    </dialog>
  );
}
