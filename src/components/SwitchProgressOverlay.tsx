import { useEffect, useMemo, useState } from "react";
import { Check, Circle, Loader2, Minus, X } from "lucide-react";
import { useAccountStore } from "../stores/useAccountStore";
import type { SwitchProgress, SwitchStepId, SwitchStepStatus } from "../types/codex";

interface Props {
  progress: SwitchProgress;
  t: (key: string) => string;
  onClose: () => void;
  onRetry: () => void;
}

const STEP_IDS: SwitchStepId[] = [
  "credentials",
  "accessToken",
  "refreshTokens",
  "stopRuntime",
  "writeCredentials",
  "syncSettings",
  "startClient",
];

type StepMap = Record<SwitchStepId, SwitchStepStatus>;

function initialSteps(): StepMap {
  return {
    credentials: "pending",
    accessToken: "pending",
    refreshTokens: "pending",
    stopRuntime: "pending",
    writeCredentials: "pending",
    syncSettings: "pending",
    startClient: "pending",
  };
}

export function SwitchProgressOverlay({ progress, t, onClose, onRetry }: Props) {
  const accounts = useAccountStore((s) => s.accounts);
  const [steps, setSteps] = useState<StepMap>(() => initialSteps());

  useEffect(() => {
    setSteps((prev) => {
      const next = { ...prev };
      if (progress.step) {
        next[progress.step] = progress.stepStatus ?? "running";
      }
      if (progress.status === "completed") {
        for (const id of STEP_IDS) {
          if (next[id] === "pending" || next[id] === "running") next[id] = "completed";
        }
      }
      if (progress.status === "error") {
        for (const id of STEP_IDS) {
          if (next[id] === "running") next[id] = "pending";
        }
      }
      return next;
    });
  }, [progress]);

  useEffect(() => {
    if (progress.status !== "completed") return;
    const timer = window.setTimeout(onClose, 1600);
    return () => window.clearTimeout(timer);
  }, [progress.status, onClose]);

  const account = useMemo(
    () => accounts.find((item) => item.id === progress.accountId),
    [accounts, progress.accountId],
  );
  const details = progress.details ?? {};
  const isError = progress.status === "error";
  const isCompleted = progress.status === "completed";
  const progressValue = Number.isFinite(progress.progress)
    ? Math.max(0, Math.min(100, progress.progress))
    : 0;

  const statusLabel = isCompleted
    ? t("switch.completed")
    : isError
      ? t("switch.failed")
      : (() => {
          const active = STEP_IDS.find((id) => steps[id] === "running");
          return active ? t(`switch.step.${active}`) : t("switch.title");
        })();

  const text = (key: string) => (typeof details[key] === "string" ? String(details[key]) : "");
  const expiryText = (value: unknown): string => {
    if (typeof value !== "number") return "";
    const diff = value - Date.now() / 1000;
    const date = new Date(value * 1000).toLocaleString("zh-CN", { hour12: false });
    let relative: string;
    if (diff <= 0) return `${date}（${t("switch.confirm.expired")}）`;
    if (diff >= 86400) relative = `${Math.ceil(diff / 86400)}${t("switch.confirm.daysLater")}`;
    else if (diff >= 3600) relative = `${Math.ceil(diff / 3600)}${t("switch.confirm.hoursLater")}`;
    else relative = `${Math.max(1, Math.ceil(diff / 60))}${t("switch.confirm.minutesLater")}`;
    return `${date}（${relative}）`;
  };

  const stepDetail = (id: SwitchStepId): string => {
    switch (id) {
      case "credentials": {
        const parts = [text("codexHome"), text("email")].filter(Boolean);
        if (details.accountKind === "apikey") parts.push(t("switch.detail.credentials.apikey"));
        return parts.join(" · ") || t("switch.detail.credentials.oauth");
      }
      case "accessToken": {
        const expiry = expiryText(details.expiresAt);
        const label = text("email") || text("accountKind");
        if (details.refreshDue === true) return t("switch.detail.accessToken.due");
        return expiry
          ? `access_token: ${t("switch.confirm.expires")} ${expiry}${label ? ` · ${label}` : ""}`
          : t("switch.detail.accessToken.valid");
      }
      case "refreshTokens":
        if (steps.refreshTokens === "skipped") return t("switch.detail.refreshTokens.skipped");
        if (steps.refreshTokens === "error") return progress.error || "";
        return t("switch.detail.refreshTokens.done");
      case "stopRuntime":
        return typeof details.stopped === "number" && details.stopped > 0
          ? t("switch.detail.stopRuntime.done")
          : t("switch.detail.stopRuntime.skipped");
      case "writeCredentials": {
        const store = text("store");
        return store
          ? `${t("switch.detail.writeCredentials.done")} (${store})`
          : t("switch.detail.writeCredentials.done");
      }
      case "syncSettings":
        return t("switch.detail.syncSettings.done");
      case "startClient":
        if (steps.startClient === "skipped") return t("switch.detail.startClient.skipped");
        if (steps.startClient === "error") return t("switch.detail.startClient.error");
        return progress.launchMode === "cli"
          ? t("switch.detail.startClient.cli")
          : t("switch.detail.startClient.desktop");
    }
  };

  const renderIcon = (status: SwitchStepStatus) => {
    switch (status) {
      case "running":
        return <Loader2 size={14} className="spin" />;
      case "completed":
        return <Check size={14} />;
      case "skipped":
        return <Minus size={14} />;
      case "error":
        return <X size={14} />;
      default:
        return <Circle size={9} />;
    }
  };

  return (
    <div className="modal-backdrop">
      <div className="modal progress-modal" role="dialog" aria-modal="true" aria-label={t("switch.title")}>
        <div className="progress-header">
          <div
            className={`progress-badge ${isError ? "error" : isCompleted ? "completed" : ""}`}
          >
            {isError ? <X size={18} /> : isCompleted ? <Check size={18} /> : <Loader2 size={18} className="spin" />}
          </div>
          <div className="progress-heading">
            <h2>{isCompleted ? t("switch.completed") : t("switch.title")}</h2>
            <p>{account?.email ?? progress.accountId}</p>
          </div>
        </div>

        <div className="progress-overview">
          <div className="progress-stage-row">
            <span>{statusLabel}</span>
            <span>{Math.round(progressValue)}%</span>
          </div>
          <div className="progress-track">
            <div
              className={`progress-fill ${isError ? "error" : ""}`}
              style={{ width: `${progressValue}%` }}
            />
          </div>
        </div>

        <div className="progress-steps">
          {STEP_IDS.map((id) => {
            const status = steps[id];
            const detail = status !== "pending" ? stepDetail(id) : "";
            return (
              <div key={id} className={`progress-step ${status}`}>
                <span className="progress-step-icon">{renderIcon(status)}</span>
                <div className="progress-step-content">
                  <div className="progress-step-title">
                    <strong>{t(`switch.step.${id}`)}</strong>
                    <span>{t(`switch.status.${status}`)}</span>
                  </div>
                  {detail && <div className="progress-step-detail">{detail}</div>}
                </div>
              </div>
            );
          })}
        </div>

        {isError && progress.error && (
          <div className="progress-error" role="alert">{progress.error}</div>
        )}

        {(isError || isCompleted) && (
          <div className="progress-footer">
            <button className="btn" onClick={onClose}>{t("switch.close")}</button>
            {isError && (
              <button className="btn btn-primary" onClick={onRetry}>
                <Loader2 size={13} /> {t("switch.retry")}
              </button>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
