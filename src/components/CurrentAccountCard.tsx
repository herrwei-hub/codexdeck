import { Subscription } from "./Subscription";
import { useSkydive } from "./useSkydive";
import { Power, RefreshCw } from "lucide-react";
import type { CodexAccount } from "../types/codex";
import { planLabel, relativeTime, resetLabel } from "../format";
import { QuotaRing } from "./QuotaRing";

interface Props {
  account: CodexAccount | null;
  hasAccounts: boolean;
  busy: boolean;
  refreshing: boolean;
  onRefresh: () => void;
  onRestart: () => void;
  t: (key: string) => string;
}

export function CurrentAccountCard({ account, hasAccounts, busy, refreshing, onRefresh, onRestart, t }: Props) {
  const plan = account ? planLabel(account) : null;
  const quota = account?.quota;
  const sky = useSkydive(quota, t);

  return (
    <section className="current-card">
      <div className="current-identity">
        <div className="current-kicker">{t("current.label")}</div>
        {account ? (
          <>
            <div className="current-email">
              <span className="truncate" title={account.email}>{account.email}</span>
              {plan && <span className="badge badge-plan" data-plan={plan}>{plan}</span>}
            </div>
            <div className="current-meta">
              {account.auth_mode === "apikey" ? "API Key" : t("account.oauth")}
              {account.last_switched_at
                ? ` · ${t("account.lastSwitched")} ${relativeTime(account.last_switched_at, t)}`
                : account.last_used > 0 && ` · ${t("account.lastUsed")} ${relativeTime(account.last_used, t)}`}
            </div>
            <Subscription account={account} t={t} />
          </>
        ) : (
          <>
            <div className="current-email">{t("current.empty")}</div>
            <div className="current-meta">{t(hasAccounts ? "current.hint" : "current.addHint")}</div>
          </>
        )}
      </div>

      <div className="current-right">
        {account && account.auth_mode !== "apikey" && (
          <div className="ring-group">
            <QuotaRing
              percent={quota?.hourly_percentage}
              label="5H"
              sublabel={resetLabel(quota?.hourly_reset_time, t)}
            />
            <QuotaRing
              percent={quota?.weekly_percentage}
              label="WEEK"
              sublabel={resetLabel(quota?.weekly_reset_time, t)}
            />
            {sky && <QuotaRing label="SkyDive" percent={sky.percent} color={sky.color} sublabel={sky.short} />}
          </div>
        )}
        <div className="current-actions">
          <button
            className="btn btn-icon"
            title={t(refreshing ? "action.refreshing" : "action.refreshQuota")}
            aria-busy={refreshing}
            onClick={onRefresh}
            disabled={busy || refreshing || !account}
          >
            <RefreshCw size={15} className={refreshing ? "spin" : undefined} />
          </button>
          <button className="btn btn-accent" onClick={onRestart} title={t("current.restart")}>
            <Power size={14} />
            {t("current.restart")}
          </button>
        </div>
      </div>
    </section>
  );
}
