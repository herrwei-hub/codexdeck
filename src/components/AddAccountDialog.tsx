import { useState } from "react";
import { X } from "lucide-react";
import { codexApi } from "../services/codex";
import { useAccountStore } from "../stores/useAccountStore";
import type { CodexAccount } from "../types/codex";

type Tab = "oauth" | "token" | "apikey" | "local";

interface Props {
  onClose: () => void;
  t: (key: string) => string;
}

export function AddAccountDialog({ onClose, t }: Props) {
  const [tab, setTab] = useState<Tab>("oauth");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [accessToken, setAccessToken] = useState("");
  const [refreshToken, setRefreshToken] = useState("");
  const [idToken, setIdToken] = useState("");
  const [email, setEmail] = useState("");
  const [apiKey, setApiKey] = useState("");
  const [apiBaseUrl, setApiBaseUrl] = useState("");
  const [jsonContent, setJsonContent] = useState("");

  const addAccount = useAccountStore((s) => s.addAccount);
  const notify = useAccountStore((s) => s.notify);

  const run = async (action: () => Promise<CodexAccount>) => {
    setBusy(true);
    setError(null);
    try {
      const account = await action();
      await addAccount(account);
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const tabs: Array<{ key: Tab; label: string }> = [
    { key: "oauth", label: t("dialog.oauth") },
    { key: "token", label: t("dialog.token") },
    { key: "apikey", label: t("dialog.apikey") },
    { key: "local", label: t("dialog.local") },
  ];

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <h2>{t("dialog.title")}</h2>
          <button className="btn btn-icon" onClick={onClose}><X size={16} /></button>
        </div>
        <div className="modal-body">
          <div className="tabs">
            {tabs.map((item) => (
              <button
                key={item.key}
                className={`tab ${tab === item.key ? "active" : ""}`}
                onClick={() => { setTab(item.key); setError(null); }}
              >
                {item.label}
              </button>
            ))}
          </div>

          {tab === "oauth" && (
            <>
              <p className="hint">{t("dialog.oauthDesc")}</p>
              <button
                className="btn btn-primary"
                style={{ width: "100%", justifyContent: "center" }}
                disabled={busy}
                onClick={() => {
                  setBusy(true);
                  codexApi.oauthStart().then(() => {
                    notify(t("dialog.oauthDesc"), "info");
                    onClose();
                  }).catch((err) => { setError(String(err)); setBusy(false); });
                }}
              >
                {t("dialog.startOAuth")}
              </button>
            </>
          )}

          {tab === "token" && (
            <>
              <p className="hint">{t("dialog.tokenDesc")}</p>
              <div className="field">
                <label>Auth JSON</label>
                <textarea
                  value={jsonContent}
                  onChange={(e) => setJsonContent(e.target.value)}
                  placeholder='{"tokens": {"access_token": "...", "refresh_token": "..."}}'
                />
              </div>
              <button
                className="btn btn-primary"
                disabled={busy || !jsonContent.trim()}
                onClick={() => run(() => codexApi.importAuthJson(jsonContent, email || undefined))}
              >
                {t("dialog.importJson")}
              </button>
              <div style={{ height: 14 }} />
              <div className="field">
                <label>access_token</label>
                <input value={accessToken} onChange={(e) => setAccessToken(e.target.value)} placeholder="eyJ..." />
              </div>
              <div className="field">
                <label>refresh_token (optional)</label>
                <input value={refreshToken} onChange={(e) => setRefreshToken(e.target.value)} />
              </div>
              <div className="field">
                <label>id_token (optional)</label>
                <input value={idToken} onChange={(e) => setIdToken(e.target.value)} />
              </div>
              <div className="field">
                <label>email (optional)</label>
                <input value={email} onChange={(e) => setEmail(e.target.value)} placeholder="name@example.com" />
              </div>
              <button
                className="btn"
                disabled={busy || !accessToken.trim()}
                onClick={() => run(() =>
                  codexApi.addAccountWithToken(accessToken, refreshToken, idToken, email),
                )}
              >
                {t("dialog.token")}
              </button>
            </>
          )}

          {tab === "apikey" && (
            <>
              <p className="hint">{t("dialog.apikeyDesc")}</p>
              <div className="field">
                <label>OPENAI_API_KEY</label>
                <input value={apiKey} onChange={(e) => setApiKey(e.target.value)} placeholder="sk-..." />
              </div>
              <div className="field">
                <label>email (optional)</label>
                <input value={email} onChange={(e) => setEmail(e.target.value)} placeholder="api-key@example.com" />
              </div>
              <div className="field">
                <label>Base URL (optional)</label>
                <input value={apiBaseUrl} onChange={(e) => setApiBaseUrl(e.target.value)} placeholder="https://api.openai.com/v1" />
              </div>
              <button
                className="btn btn-primary"
                disabled={busy || !apiKey.trim()}
                onClick={() => run(() =>
                  codexApi.addAccountWithApiKey(apiKey, email || undefined, apiBaseUrl || undefined),
                )}
              >
                {t("dialog.apikey")}
              </button>
            </>
          )}

          {tab === "local" && (
            <>
              <p className="hint">{t("dialog.localDesc")}</p>
              <button
                className="btn btn-primary"
                disabled={busy}
                onClick={() => run(() => codexApi.importFromLocal())}
              >
                {t("dialog.importLocal")}
              </button>
            </>
          )}

          {error && (
            <div style={{ color: "var(--danger)", marginTop: 14, fontSize: 12 }}>{error}</div>
          )}
        </div>
      </div>
    </div>
  );
}
