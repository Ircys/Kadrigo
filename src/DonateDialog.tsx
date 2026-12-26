import buycoffee from "../assets/qr-buycoffee.png";
import kofi from "../assets/qr-ko-fi.png";
import { language, t } from "./language";
import { useModal } from "./modal";

const PLACES = {
  en: { name: "Ko-fi", address: "ko-fi.com/ircys", code: kofi },
  pl: { name: "buycoffee.to", address: "buycoffee.to/ircys", code: buycoffee },
};

/** Lies in the app while the pages open in the browser, for those who would rather pay with a phone. */
export function DonateDialog({ onClose }: { onClose: () => void }) {
  const dialog = useModal();
  const { name, address, code } = PLACES[language];
  return (
    <dialog ref={dialog} className="support" onClose={onClose}>
      <h2>{t("Support Kadrigo")}</h2>
      <p>{t("GitHub Sponsors and {name} have opened in your browser. You can also scan this code with your phone.", { name })}</p>
      <figure>
        <img src={code} alt={t("QR code for {address}", { address })} />
        <figcaption>{address}</figcaption>
      </figure>
      <p className="hint">{t("Kadrigo is free with or without a donation. Thank you!")}</p>
      <div className="actions">
        <button data-first className="primary" onClick={onClose}>{t("Close")}</button>
      </div>
    </dialog>
  );
}
