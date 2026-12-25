import { useState } from "react";
import { ArrowDownRight, LogOut, X } from "lucide-react";
import { codexApi } from "../services/codex";

interface Props {
  onClose: () => void;
  t: (key: string) => string;
}

export function CloseBehaviorDialog({ onClose, t }: Props) {
  const [remember, setRemember] = useState(false);
  const [busy, setBusy] = useState(false);

  const choose = async (decision: "tray" | "quit") => {
    if (busy) return;
    setBusy(true);
    try {
      await codexApi.resolveClose(decision, remember);
      // tray keeps the app alive but hides the window; close the dialog locally.
      if (decision === "tray") onClose();
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal close-modal"
        role="dialog"
        aria-modal="true"
        aria-label={t("close.title")}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="modal-head">
          <h2>{t("close.title")}</h2>
          <button className="icon-btn" onClick={onClose} aria-label={t("switch.confirm.cancel")}>
            <X size={16} />
          </button>
        </div>
        <p className="close-subtitle">{t("close.subtitle")}</p>

        <button
          className="close-choice"
          disabled={busy}
          onClick={() => void choose("tray")}
        >
          <span className="close-choice-icon tray"><ArrowDownRight size={22} strokeWidth={2.4} /></span>
          <span className="close-choice-text">
            <strong>{t("close.tray")}</strong>
            <small>{t("close.trayDesc")}</small>
          </span>
        </button>

        <button
          className="close-choice"
          disabled={busy}
          onClick={() => void choose("quit")}
        >
          <span className="close-choice-icon quit"><LogOut size={22} strokeWidth={2.4} /></span>
          <span className="close-choice-text">
            <strong>{t("close.quit")}</strong>
            <small>{t("close.quitDesc")}</small>
          </span>
        </button>

        <label className="close-remember">
          <input
            type="checkbox"
            checked={remember}
            onChange={(e) => setRemember(e.target.checked)}
          />
          {t("close.remember")}
        </label>
      </div>
    </div>
  );
}
