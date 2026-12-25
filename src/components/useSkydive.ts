import { resetLabel } from "../format";
import { useAccountStore } from "../stores/useAccountStore";
import type { CodexQuota } from "../types/codex";

export function useSkydive(quota: CodexQuota | null | undefined, t: (key: string) => string) {
  const visible = useAccountStore((state) => state.config.showSkydive);
  const usage = quota?.skydive;
  if (!visible || !usage || !Number.isFinite(usage.remaining_percent)) return null;

  const percent = Number(usage.remaining_percent.toFixed(1));
  const reset = resetLabel(usage.reset_at, t);
  // Cockpit estimates the trial balance against a 60-minute allowance.
  const minutes = usage.is_trial
    ? t("sky.left").replace("{minutes}", String(Number((usage.remaining_percent * 60 / 100).toFixed(1))))
    : "";
  return {
    label: usage.is_trial ? `SkyDive · ${t("sky.trial")}` : "SkyDive",
    percent,
    color: "var(--skydive)",
    detail: [minutes, reset].filter(Boolean).join(" · "),
    short: minutes || reset,
  };
}
