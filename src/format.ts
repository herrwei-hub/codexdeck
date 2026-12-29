import type { AppConfig, CodexAccount } from "./types/codex";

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

const names = new Intl.Collator("zh-CN", { sensitivity: "base" });

export function sortAccounts(accounts: CodexAccount[], order: AppConfig["accountSort"]) {
  if (order === "added") return accounts;
  return [...accounts].sort((a, b) => {
    if (order === "alias") {
      const left = a.account_name?.trim() ?? "";
      const right = b.account_name?.trim() ?? "";
      if (Boolean(left) !== Boolean(right)) return left ? -1 : 1;
      const byAlias = names.compare(left, right);
      if (byAlias) return byAlias;
    }
    return names.compare(a.email.trim(), b.email.trim()) || a.id.localeCompare(b.id);
  });
}

export function subscriptionInfo(account: CodexAccount, t: (key: string) => string, now = Date.now()) {
  const raw = account.subscription_active_until?.trim();
  if (!raw || account.auth_mode === "apikey" || account.plan_type?.toLowerCase() === "free") return null;
  const numeric = Number(raw);
  const end = Number.isFinite(numeric)
    ? numeric * (numeric < 1e12 ? 1000 : 1)
    : Date.parse(raw);
  if (!Number.isFinite(end) || end <= 0 || end > 8.64e15) return null;
  const hours = (end - now) / 3600000;
  const days = Math.ceil(hours / 24);
  const label = hours <= 0 ? t("sub.expired")
    : hours < 24 ? t("sub.hours").replace("{n}", String(Math.ceil(hours)))
    : t("sub.days").replace("{n}", days > 99 ? "99+" : String(days));
  return { label, date: new Date(end).toLocaleString(undefined, { hour12: false }),
    tone: hours <= 0 ? "danger" : days <= 7 ? "warn" : "success" };
}
