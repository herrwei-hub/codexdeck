import { Subscription } from "./Subscription";
import { useSkydive } from "./useSkydive";
import { useId, useRef } from "react";
import { MoreHorizontal, RefreshCw, Trash2, Pencil, Copy } from "lucide-react";
import type { CodexAccount } from "../types/codex";
import {
  initials,
  accountStatus,
  planLabel,
  quotaColor,
  relativeTime,
  resetLabel,
} from "../format";

interface Props {
  account: CodexAccount;
  isCurrent: boolean;
  busy: boolean;
  refreshing: boolean;
  onSwitch: () => void;
  onRefresh: () => void;
  onDelete: () => void;
  onRename: () => void;
  t: (key: string) => string;
}

function QuotaBar({ label, percent, reset, color }: { label: string; percent?: number; reset: string; color?: string }) {
  const value = Math.max(0, Math.min(100, percent ?? 0));
  return (
    <div className="quota-line">
      <span>{label}</span>
      <span className="quota-pct" style={{ color: percent == null ? undefined : color ?? quotaColor(value) }}>
        {percent == null ? "—" : `${value}%`}
      </span>
      <div className="quota-track">
        <div className="quota-fill" style={{ width: `${value}%`, backgroundColor: color ?? quotaColor(value) }} />
      </div>
      {reset && <div className="quota-reset">{reset}</div>}
    </div>
  );
}

export function AccountCard({
  account,
  isCurrent,
  busy,
  refreshing,
  onSwitch,
  onRefresh,
  onDelete,
  onRename,
  t,
}: Props) {
  const menuId = useId();
  const trigger = useRef<HTMLButtonElement>(null);
  const quota = account.quota;
  const sky = useSkydive(quota, t);
  const plan = planLabel(account);
  const status = accountStatus(account);
  const description = [
    account.account_name,
    account.auth_mode === "apikey" ? "API Key" : t("account.oauth"),
    account.last_used > 0 && `${t("account.lastUsed")} ${relativeTime(account.last_used, t)}`,
  ].filter(Boolean).join("  ·  ");
  const tags = account.tags.join(" · ");

  return (
    <div className={`account-card ${isCurrent ? "is-current" : ""}`}>
      <div className="account-id">
        <div className="avatar">{initials(account.email)}</div>
        <div style={{ minWidth: 0 }}>
          <div className="account-email">
            <span className="truncate" title={account.email}>{account.email}</span>
            {plan && <span className="badge badge-plan" data-plan={plan}>{plan}</span>}
            {isCurrent && <span className="badge badge-current">{t("account.current")}</span>}
            {status === "exhausted" && <span className="badge badge-limit">{t("filter.exhausted")}</span>}
            {status === "reauth" && <span className="badge badge-warn">{t("account.reauth")}</span>}
          </div>
          <div className="account-desc truncate" title={description}>{description}</div>
          <Subscription account={account} t={t} />
          {tags && <div className="account-tags truncate" title={tags}>{tags}</div>}
        </div>
      </div>

      <div className="quota-bars">
        {account.auth_mode !== "apikey" ? (
          <>
            <QuotaBar
              label={t("account.hourly")}
              percent={quota?.hourly_percentage}
              reset={resetLabel(quota?.hourly_reset_time, t)}
            />
            <QuotaBar
              label={t("account.weekly")}
              percent={quota?.weekly_percentage}
              reset={resetLabel(quota?.weekly_reset_time, t)}
            />
            {sky && <QuotaBar label={sky.label} percent={sky.percent} color={sky.color} reset={sky.detail} />}
          </>
        ) : (
          <div className="badge badge-muted" style={{ width: "fit-content" }}>
            {plan ?? "API KEY"}
          </div>
        )}
      </div>

      <div className="account-actions">
        {isCurrent ? (
          <span className="in-use"><span className="pulse" />{t("account.inUse")}</span>
        ) : (
          <button className="btn btn-sm btn-accent" onClick={onSwitch} disabled={busy}>
            {busy ? t("account.switching") : t("account.switch")}
          </button>
        )}
        <button
          className="btn btn-icon"
          title={t(refreshing ? "action.refreshing" : "action.refreshQuota")}
          aria-busy={refreshing}
          onClick={onRefresh}
          disabled={busy || refreshing}
        >
          <RefreshCw size={14} className={refreshing ? "spin" : undefined} />
        </button>
        <button ref={trigger} className="btn btn-icon" aria-label={t("account.more")} popoverTarget={menuId}>
          <MoreHorizontal size={16} />
        </button>
        <div
          id={menuId}
          popover="auto"
          role="group"
          aria-label={t("account.more")}
          className="account-menu"
          onBeforeToggle={(event) => {
            if (event.newState !== "open" || !trigger.current || CSS.supports("position-area: bottom span-left")) return;
            const menu = event.currentTarget;
            const rect = trigger.current.getBoundingClientRect();
            const above = window.innerHeight - rect.bottom < 138;
            menu.style.right = `${window.innerWidth - rect.right}px`;
            menu.style.top = above ? "auto" : `${rect.bottom + 6}px`;
            menu.style.bottom = above ? `${window.innerHeight - rect.top + 6}px` : "auto";
            const close = () => menu.hidePopover();
            const controller = new AbortController();
            const options = { capture: true, signal: controller.signal };
            window.addEventListener("scroll", close, options);
            window.addEventListener("resize", close, options);
            menu.addEventListener("beforetoggle", () => controller.abort(), { once: true });
          }}
          onClickCapture={(e) => {
            if ((e.target as Element).closest("button")) e.currentTarget.hidePopover();
          }}
        >
          <button onClick={onRename}><Pencil size={14} /> {t("account.edit")}</button>
          <button onClick={() => void navigator.clipboard.writeText(account.email)}>
            <Copy size={14} /> {t("account.copy")}
          </button>
          <button className="menu-delete" onClick={onDelete}>
            <Trash2 size={14} /> {t("account.delete")}
          </button>
        </div>
      </div>
    </div>
  );
}
