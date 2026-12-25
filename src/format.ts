import type { CodexAccount } from "./types/codex";

export function relativeTime(timestamp: number | null | undefined, t: (k: string) => string): string {
  if (!timestamp) return "";
  const diff = Math.max(0, Date.now() / 1000 - timestamp);
  if (diff < 60) return t("account.justNow");
  if (diff < 3600) return `${Math.floor(diff / 60)}${t("account.minutesAgo")}`;
  if (diff < 86400) return `${Math.floor(diff / 3600)}${t("account.hoursAgo")}`;
  return `${Math.floor(diff / 86400)}${t("account.daysAgo")}`;
}

export function resetLabel(resetAt: number | null | undefined, t: (k: string) => string): string {
  if (!resetAt) return "";
  const diff = resetAt - Date.now() / 1000;
  if (diff <= 0) return t("account.reset");
  const minutes = Math.ceil(diff / 60);
  const hours = Math.floor(minutes / 60);
  const days = Math.floor(hours / 24);
  const parts = [
    days && `${days}${t("account.dayUnit")}`,
    hours % 24 && `${hours % 24}${t("account.hourUnit")}`,
    !days && minutes % 60 && `${minutes % 60}${t("account.minuteUnit")}`,
  ];
  return parts.filter(Boolean).join(" ") + t("account.resetSuffix");
}

export function quotaColor(percent: number): string {
  if (percent <= 15) return "var(--danger)";
  if (percent <= 50) return "var(--warn)";
  return "var(--success)";
}

export function accountStatus(account: CodexAccount): "available" | "reauth" | "exhausted" {
  if (account.auth_mode === "apikey") return "available";
  if (account.requires_reauth) return "reauth";
  const quota = account.quota;
  if (quota && (quota.hourly_percentage <= 0 || quota.weekly_percentage <= 0)) {
    return "exhausted";
  }
  return "available";
}

export function planLabel(account: CodexAccount): string | null {
  const raw = account.plan_type;
  if (!raw) return null;
  const upper = raw.toUpperCase();
  if (upper.includes("PLUS")) return "PLUS";
  if (upper.includes("PRO")) return "PRO";
  if (upper.includes("TEAM")) return "TEAM";
  if (upper.includes("ENTERPRISE")) return "ENTERPRISE";
  if (upper === "API_KEY") return "API KEY";
  return raw;
}

export function initials(email: string): string {
  const head = email.trim().split("@")[0] ?? "?";
  return head.charAt(0).toUpperCase() || "?";
}
