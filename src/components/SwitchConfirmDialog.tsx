import { useSkydive } from "./useSkydive";
import { Play, RefreshCw, UserRound, X } from "lucide-react";
import { planLabel, quotaColor, resetLabel } from "../format";
import type { CodexAccount } from "../types/codex";

interface Props {
  account: CodexAccount;
  onClose: () => void;
  onConfirm: (launchAfter: boolean) => void;
  onReauth: () => void;
  t: (key: string) => string;
}

function jwtExpiration(token?: string | null): number | null {
  if (!token) return null;
  const segment = token.split(".")[1];
  if (!segment) return null;
  try {
    const normalized = segment.replace(/-/g, "+").replace(/_/g, "/");
    const padded = normalized.padEnd(Math.ceil(normalized.length / 4) * 4, "=");
    const json = decodeURIComponent(
      Array.from(atob(padded), (c) => "%" + c.charCodeAt(0).toString(16).padStart(2, "0")).join(""),
    );
    const exp = JSON.parse(json).exp;
    return typeof exp === "number" ? exp : null;
  } catch {
    return null;
  }
}

function tokenExpiryText(token: string | null | undefined, t: (key: string) => string): string {
  const exp = jwtExpiration(token);
  if (!exp) return "-";
  const diff = exp - Date.now() / 1000;
  const date = new Date(exp * 1000).toLocaleString("zh-CN", { hour12: false });
  if (diff <= 0) return `${date}（${t("switch.confirm.expired")}）`;
  let relative: string;
  if (diff >= 86400) relative = `${Math.ceil(diff / 86400)}${t("switch.confirm.daysLater")}`;
  else if (diff >= 3600) relative = `${Math.ceil(diff / 3600)}${t("switch.confirm.hoursLater")}`;
  else relative = `${Math.max(1, Math.ceil(diff / 60))}${t("switch.confirm.minutesLater")}`;
  return `${date}（${relative}）`;
}

function QuotaBar({
  label,
  percent,
  detail,
  color = quotaColor(percent),
}: {
  label: string;
  percent: number;
  detail?: string;
  color?: string;
}) {
  return (
    <div className="preview-quota">
      <div className="preview-quota-head">
        <strong>{label}</strong>
        <span style={{ color }}>{percent}%</span>
      </div>
      <div className="preview-quota-track">
        <div
          className="preview-quota-fill"
          style={{ width: `${Math.min(100, Math.max(0, percent))}%`, background: color }}
        />
      </div>
      {detail && <div className="preview-quota-sub">{detail}</div>}
    </div>
  );
}

export function SwitchConfirmDialog({ account, onClose, onConfirm, onReauth, t }: Props) {
  const plan = planLabel(account);
  const quota = account.quota;
  const sky = useSkydive(quota, t);
  const isApiKey = account.auth_mode === "apikey";

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal preview-modal"
        role="dialog"
        aria-modal="true"
        aria-label={t("switch.confirm.title")}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="modal-head">
          <div className="preview-title-group">
            <span className="preview-title-icon"><Play size={16} fill="currentColor" /></span>
            <h2>{t("switch.confirm.title")}</h2>
          </div>
          <button className="icon-btn" onClick={onClose} aria-label={t("switch.confirm.cancel")}>
            <X size={16} />
          </button>
        </div>

        <div className="preview-body">
          <div className="preview-account">
            <div className="preview-avatar"><UserRound size={20} /></div>
            <div className="preview-account-main">
              <div className="preview-account-row">
                <strong>{account.email}</strong>
                {plan && <span className="preview-plan">{plan}</span>}
              </div>
              <div className="preview-account-sub">
                {isApiKey
                  ? "API Key"
                  : t("dialog.oauth") + " · " + (account.requires_reauth ? t("account.reauth") : "")}
              </div>
            </div>
          </div>

          <p className="preview-note">{t("switch.confirm.note")}</p>

          <div className="preview-meta-grid">
            <div>
              <div className="preview-meta-label">{t("switch.confirm.userId")}</div>
              <div className="preview-meta-value">{account.user_id || "-"}</div>
            </div>
            <div>
              <div className="preview-meta-label">{t("switch.confirm.accountId")}</div>
              <div className="preview-meta-value">{account.account_id || "-"}</div>
            </div>
            <div>
              <div className="preview-meta-label">{t("switch.confirm.plan")}</div>
              <div className="preview-meta-value">
                {account.subscription_active_until
                  ? new Date(account.subscription_active_until).toLocaleString("zh-CN", { hour12: false })
                  : "-"}
              </div>
            </div>
          </div>

          {!isApiKey && (
            <div className="preview-meta-grid two">
              <div>
                <div className="preview-meta-label">{t("switch.confirm.accessToken")}</div>
                <div className="preview-meta-value">
                  {t("switch.confirm.expires")}：{tokenExpiryText(account.tokens.access_token, t)}
                </div>
              </div>
              <div>
                <div className="preview-meta-label">{t("switch.confirm.idToken")}</div>
                <div className="preview-meta-value">
                  {t("switch.confirm.expires")}：{tokenExpiryText(account.tokens.id_token, t)}
                </div>
              </div>
            </div>
          )}

          {quota && (
            <div className="preview-quota-list">
              <QuotaBar
                label="5h"
                percent={quota.hourly_percentage}
                detail={resetLabel(quota.hourly_reset_time, t)}
              />
              <QuotaBar
                label="Weekly"
                percent={quota.weekly_percentage}
                detail={resetLabel(quota.weekly_reset_time, t)}
              />
              {sky && <QuotaBar label={sky.label} percent={sky.percent} color={sky.color} detail={sky.detail} />}
            </div>
          )}
        </div>

        <div className="preview-footer">
          <button className="btn" onClick={onClose}>{t("switch.confirm.cancel")}</button>
          <div className="preview-footer-right">
            {account.requires_reauth && (
              <button className="btn" onClick={onReauth}>
                <RefreshCw size={14} /> {t("switch.confirm.reauth")}
              </button>
            )}
            <button className="btn" onClick={() => onConfirm(false)}>
              {t("switch.confirm.switch")}
            </button>
            <button className="btn btn-primary" onClick={() => onConfirm(true)}>
              <Play size={14} fill="currentColor" /> {t("switch.confirm.switchAndStart")}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
