import { useEffect, useMemo, useState } from "react";
import { Plus, RefreshCw, Search } from "lucide-react";
import { AccountCard } from "./components/AccountCard";
import { WindowControls } from "./components/WindowControls";
import { AboutPage } from "./components/AboutPage";
import { AddAccountDialog } from "./components/AddAccountDialog";
import { CloseBehaviorDialog } from "./components/CloseBehaviorDialog";
import { CurrentAccountCard } from "./components/CurrentAccountCard";
import { SettingsPage } from "./components/SettingsPage";
import { Sidebar } from "./components/Sidebar";
import { StatusStrip } from "./components/StatusStrip";
import { SwitchConfirmDialog } from "./components/SwitchConfirmDialog";
import { SwitchProgressOverlay } from "./components/SwitchProgressOverlay";
import { accountStatus, sortAccounts } from "./format";
import { translator } from "./i18n";
import { listenCloseRequest, listenOAuthComplete, listenSwitchProgress, codexApi } from "./services/codex";
import { startQuotaAutoRefresh, useAccountStore } from "./stores/useAccountStore";
import type { CodexAccount, PageKey } from "./types/codex";

type Filter = "all" | ReturnType<typeof accountStatus> | "apikey";

export default function App() {
  const [page, setPage] = useState<PageKey>("accounts");
  const [search, setSearch] = useState("");
  const [filter, setFilter] = useState<Filter>("all");
  const [dialogOpen, setDialogOpen] = useState(false);
  const [confirmAccount, setConfirmAccount] = useState<CodexAccount | null>(null);
  const [closeDialog, setCloseDialog] = useState(false);
  const [lastSwitchLaunch, setLastSwitchLaunch] = useState(true);

  const accounts = useAccountStore((s) => s.accounts);
  const loading = useAccountStore((s) => s.loading);
  const currentAccount = useAccountStore((s) => s.currentAccount);
  const config = useAccountStore((s) => s.config);
  const storageInfo = useAccountStore((s) => s.storageInfo);
  const busyAccountId = useAccountStore((s) => s.busyAccountId);
  const progress = useAccountStore((s) => s.progress);
  const toast = useAccountStore((s) => s.toast);
  const load = useAccountStore((s) => s.load);
  const switchAccount = useAccountStore((s) => s.switchAccount);
  const refreshQuota = useAccountStore((s) => s.refreshQuota);
  const refreshAllQuotas = useAccountStore((s) => s.refreshAllQuotas);
  const refreshingAll = useAccountStore((s) => s.refreshingAll);
  const refreshingIds = useAccountStore((s) => s.refreshingIds);
  const refreshing = refreshingAll || refreshingIds.length > 0;
  const deleteAccount = useAccountStore((s) => s.deleteAccount);
  const setProgress = useAccountStore((s) => s.setProgress);
  const notify = useAccountStore((s) => s.notify);
  const clearToast = useAccountStore((s) => s.clearToast);

  const t = useMemo(() => translator(config.language), [config.language]);

  useEffect(() => {
    void load();
    const cancelRefresh = startQuotaAutoRefresh();
    let active = true;
    const unlisteners: Array<() => void> = [];
    void Promise.all([
      listenSwitchProgress((value) => {
        if (!active) return;
        setProgress(value);
      }),
      listenOAuthComplete((payload) => {
        if (!active) return;
        if (payload.success && payload.account) {
          void useAccountStore.getState().addAccount(payload.account);
        } else if (payload.success) {
          notify(t("toast.imported"), "success");
          void load();
        } else {
          notify(payload.error ?? "OAuth failed", "error");
        }
      }),
      listenCloseRequest(() => {
        if (active) setCloseDialog(true);
      }),
    ]).then((fns) => {
      if (active) unlisteners.push(...fns);
      else fns.forEach((fn) => fn());
    });
    return () => {
      active = false;
      cancelRefresh();
      unlisteners.forEach((fn) => fn());
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    if (!toast) return;
    const timer = window.setTimeout(clearToast, 3600);
    return () => window.clearTimeout(timer);
  }, [toast, clearToast]);

  // "system" resolves through prefers-color-scheme and keeps listening for
  // OS appearance changes; "dark" / "light" pin the theme.
  useEffect(() => {
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => {
      const resolved =
        config.theme === "system" ? (media.matches ? "dark" : "light") : config.theme;
      document.documentElement.dataset.theme = resolved;
    };
    try {
      localStorage.setItem("codexdeck-theme", config.theme);
    } catch {
      // localStorage can be unavailable; the theme still applies for this run.
    }
    apply();
    if (config.theme !== "system") return;
    media.addEventListener("change", apply);
    return () => media.removeEventListener("change", apply);
  }, [config.theme]);

  const visible = useMemo(() => {
    const query = search.trim().toLowerCase();
    const matches = accounts.filter((account) => {
      if (query) {
        const haystack = [account.email, account.account_name ?? "", ...account.tags]
          .join(" ")
          .toLowerCase();
        if (!haystack.includes(query)) return false;
      }
      if (filter === "all") return true;
      if (filter === "apikey") return account.auth_mode === "apikey";
      return accountStatus(account) === filter;
    });
    return sortAccounts(matches, config.accountSort);
  }, [accounts, search, filter, config.accountSort]);

  const filters: Array<{ key: Filter; label: string; count: number }> = [
    { key: "all", label: t("filter.all"), count: accounts.length },
    ...(["available", "exhausted", "reauth"] as const).map((key) => ({
      key, label: t(`filter.${key}`), count: accounts.filter((a) => accountStatus(a) === key).length,
    })),
    { key: "apikey", label: t("filter.apikey"), count: accounts.filter((a) => a.auth_mode === "apikey").length },
  ];

  const handleRename = (accountId: string, currentName: string) => {
    const name = window.prompt(t("account.edit"), currentName);
    if (name === null) return;
    void codexApi.updateAccount(accountId, { accountName: name }).then(() => load());
  };

  const handleDelete = (accountId: string, email: string) => {
    if (!window.confirm(`${t("confirm.delete")}\n${email}`)) return;
    void deleteAccount(accountId);
  };

  const handleConfirmSwitch = (launchAfter: boolean) => {
    if (!confirmAccount) return;
    const targetId = confirmAccount.id;
    setLastSwitchLaunch(launchAfter);
    setConfirmAccount(null);
    void switchAccount(targetId, launchAfter);
  };

  const handleRetrySwitch = () => {
    const target = progress;
    setProgress(null);
    if (!target) return;
    void switchAccount(target.accountId, lastSwitchLaunch);
  };

  return (
    <div className="shell">
      <WindowControls t={t} />
      <Sidebar page={page} onNavigate={setPage} t={t} />
      <main className="main">
        {page === "accounts" && (
          <div className="content">
            <header className="page-header">
              <div>
                <div className="eyebrow">CODEXDECK / <span>ACCOUNTS</span></div>
                <h1 className="page-title">{t("page.title")}</h1>
                <p className="page-subtitle">{t("page.subtitle")}</p>
              </div>
              <div className="header-actions">
                <button className="btn" onClick={() => void refreshAllQuotas()} disabled={refreshing} aria-busy={refreshing}>
                  <RefreshCw size={14} className={refreshing ? "spin" : undefined} />
                  {t(refreshing ? "action.refreshing" : "action.refreshQuota")}
                </button>
                <button className="btn btn-primary" onClick={() => setDialogOpen(true)}>
                  <Plus size={15} /> {t("action.addAccount")}
                </button>
              </div>
            </header>

            <StatusStrip info={storageInfo} accountCount={accounts.length} t={t} />

            <CurrentAccountCard
              account={currentAccount}
              hasAccounts={accounts.length > 0}
              busy={Boolean(busyAccountId)}
              refreshing={!!currentAccount && (refreshingAll || refreshingIds.includes(currentAccount.id))}
              onRefresh={() => currentAccount && void refreshQuota(currentAccount.id)}
              onRestart={() => void codexApi.restartCodex().catch((err) => notify(String(err), "error"))}
              t={t}
            />

            <div className="filter-row">
              <div className="search-box">
                <Search size={14} />
                <input
                  value={search}
                  aria-label={t("filter.search")}
                  onChange={(e) => setSearch(e.target.value)}
                  placeholder={t("filter.search")}
                />
              </div>
              {filters.map((item) => (
                <button
                  key={item.key}
                  className={`chip ${filter === item.key ? "active" : ""}`}
                  aria-pressed={filter === item.key}
                  onClick={() => setFilter(item.key)}
                >
                  {item.label}
                  <span>{item.count}</span>
                </button>
              ))}
            </div>

            <div className="account-list">
              {visible.length === 0 && !loading ? (
                <div className="empty-state">
                  {accounts.length === 0 ? (
                    <button className="btn btn-accent" onClick={() => setDialogOpen(true)}>
                      <Plus size={15} /> {t("action.addAccount")}
                    </button>
                  ) : t("filter.noResults")}
                </div>
              ) : (
                visible.map((account) => (
                  <AccountCard
                    key={account.id}
                    account={account}
                    isCurrent={currentAccount?.id === account.id}
                    busy={busyAccountId === account.id}
                    refreshing={refreshingAll || refreshingIds.includes(account.id)}
                    onSwitch={() => setConfirmAccount(account)}
                    onRefresh={() => void refreshQuota(account.id)}
                    onDelete={() => handleDelete(account.id, account.email)}
                    onRename={() => handleRename(account.id, account.account_name ?? "")}
                    t={t}
                  />
                ))
              )}
            </div>
          </div>
        )}

        {page === "settings" && <SettingsPage t={t} />}
        {page === "about" && <AboutPage t={t} />}
      </main>

      {dialogOpen && <AddAccountDialog onClose={() => setDialogOpen(false)} t={t} />}
      {confirmAccount && (
        <SwitchConfirmDialog
          account={accounts.find((a) => a.id === confirmAccount.id) ?? confirmAccount}
          onClose={() => setConfirmAccount(null)}
          onConfirm={handleConfirmSwitch}
          onReauth={() => { setConfirmAccount(null); setDialogOpen(true); }}
          t={t}
        />
      )}
      {progress && (
        <SwitchProgressOverlay
          progress={progress}
          t={t}
          onClose={() => setProgress(null)}
          onRetry={handleRetrySwitch}
        />
      )}
      {closeDialog && <CloseBehaviorDialog onClose={() => setCloseDialog(false)} t={t} />}
      {toast && <div className={`toast ${toast.tone}`}>{toast.message}</div>}
    </div>
  );
}
