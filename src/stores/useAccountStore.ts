import { create } from "zustand";
import { codexApi } from "../services/codex";
import type {
  AppConfig,
  CodexAccount,
  StorageInfo,
  SwitchProgress,
} from "../types/codex";

interface Toast {
  message: string;
  tone: "info" | "success" | "error";
}

interface AccountState {
  accounts: CodexAccount[];
  currentAccount: CodexAccount | null;
  config: AppConfig;
  storageInfo: StorageInfo | null;
  loading: boolean;
  busyAccountId: string | null;
  refreshingAll: boolean;
  refreshingIds: string[];
  progress: SwitchProgress | null;
  toast: Toast | null;
  load: () => Promise<void>;
  switchAccount: (accountId: string, launchAfterSwitch?: boolean) => Promise<void>;
  refreshQuota: (accountId: string, silent?: boolean) => Promise<void>;
  refreshAllQuotas: (silent?: boolean) => Promise<void>;
  addAccount: (account: CodexAccount) => Promise<void>;
  deleteAccount: (accountId: string) => Promise<void>;
  saveConfig: (patch: Partial<AppConfig>, successMessage?: string) => Promise<void>;
  setProgress: (progress: SwitchProgress | null) => void;
  notify: (message: string, tone?: Toast["tone"]) => void;
  clearToast: () => void;
}

const DEFAULT_CONFIG: AppConfig = {
  accountSort: "added",
  launchOnSwitch: true,
  showSkydive: true,
  launchMode: "desktop",
  codexAppPath: "",
  closeBehavior: "ask",
  authStore: "auto",
  language: "zh-CN",
  theme: "system",
};

export const useAccountStore = create<AccountState>((set, get) => ({
  accounts: [],
  currentAccount: null,
  config: DEFAULT_CONFIG,
  storageInfo: null,
  loading: true,
  busyAccountId: null,
  refreshingAll: false,
  refreshingIds: [],
  progress: null,
  toast: null,

  load: async () => {
    set({ loading: true });
    try {
      const [accounts, currentAccount, config, storageInfo] = await Promise.all([
        codexApi.listAccounts(),
        codexApi.getCurrentAccount(),
        codexApi.getConfig(),
        codexApi.getStorageInfo(),
      ]);
      set({ accounts, currentAccount, config, storageInfo, loading: false });
    } catch (error) {
      set({ loading: false });
      get().notify(String(error), "error");
    }
  },

  switchAccount: async (accountId, launchAfterSwitch) => {
    if (get().busyAccountId) return;
    set({ busyAccountId: accountId });
    try {
      const account = await codexApi.switchAccount(accountId, launchAfterSwitch);
      set((state) => ({
        currentAccount: account,
        accounts: state.accounts.map((item) =>
          item.id === account.id ? account : item,
        ),
        busyAccountId: null,
      }));
    } catch {
      // The step overlay already renders the failure reason.
      set({ busyAccountId: null });
    }
  },

  refreshQuota: async (accountId, silent = false) => {
    if (get().refreshingAll || get().refreshingIds.includes(accountId)) return;
    set((s) => ({ refreshingIds: [...s.refreshingIds, accountId] }));
    try {
      await codexApi.refreshQuota(accountId);
      await get().load();
      if (!silent) get().notify(get().config.language === "zh-CN" ? "配额已更新" : "Quota refreshed", "success");
    } catch (error) {
      await get().load();
      if (!silent) get().notify(String(error), "error");
    } finally {
      set((s) => ({ refreshingIds: s.refreshingIds.filter((id) => id !== accountId) }));
    }
  },

  refreshAllQuotas: async (silent = false) => {
    if (get().refreshingAll || get().refreshingIds.length > 0) return;
    set({ refreshingAll: true });
    try {
      await codexApi.refreshAllQuotas();
      await get().load();
      if (!silent) get().notify(get().config.language === "zh-CN" ? "配额已更新" : "Quota refreshed", "success");
    } catch (error) {
      await get().load();
      if (!silent) get().notify(String(error), "error");
    } finally {
      set({ refreshingAll: false });
    }
  },

  addAccount: async (account) => {
    if (account.auth_mode !== "apikey") scheduleQuotaRefresh(account.id);
    set((state) => ({
      accounts: state.accounts.some((item) => item.id === account.id)
        ? state.accounts.map((item) => item.id === account.id ? account : item)
        : [...state.accounts, account],
    }));
    await get().load();
    get().notify(get().config.language === "zh-CN" ? "账号已导入" : "Account imported", "success");
  },

  deleteAccount: async (accountId) => {
    try {
      await codexApi.deleteAccount(accountId);
      await get().load();
      get().notify(get().config.language === "zh-CN" ? "账号已删除" : "Account deleted", "success");
    } catch (error) {
      get().notify(String(error), "error");
    }
  },

  saveConfig: async (patch, successMessage) => {
    const previous = get().config;
    const next = { ...previous, ...patch };
    set({ config: next });
    try {
      await codexApi.saveConfig(next);
      if (successMessage) get().notify(successMessage, "success");
    } catch (error) {
      if (get().config === next) set({ config: previous });
      get().notify(String(error), "error");
      return;
    }
    try {
      const storageInfo = await codexApi.getStorageInfo();
      set({ storageInfo });
    } catch (error) {
      get().notify(String(error), "error");
    }
  },

  setProgress: (progress) => set({ progress }),
  notify: (message, tone = "info") => set({ toast: { message, tone } }),
  clearToast: () => set({ toast: null }),
}));

const CURRENT_INTERVAL_MS = 100_000;
const FULL_INTERVAL_MS = 15 * 60_000;

export function startQuotaAutoRefresh() {
  let cancelFull = scheduleQuotaRefresh();
  let elapsed = 0;
  // Both periods share a clock so the ninth tick runs only the full refresh.
  const timer = window.setInterval(() => {
    elapsed += CURRENT_INTERVAL_MS;
    const state = useAccountStore.getState();
    if (elapsed >= FULL_INTERVAL_MS) {
      elapsed = 0;
      cancelFull();
      if (!state.refreshingAll) cancelFull = scheduleQuotaRefresh(undefined, 0);
      return;
    }

    const current = state.currentAccount;
    if (!current || current.auth_mode === "apikey" || state.busyAccountId ||
        state.loading || state.refreshingAll || state.refreshingIds.length > 0) return;
    void state.refreshQuota(current.id, true);
  }, CURRENT_INTERVAL_MS);

  return () => {
    window.clearInterval(timer);
    cancelFull();
  };
}

// A full refresh snapshots the account list. An import during that run needs its own turn.
function scheduleQuotaRefresh(accountId?: string, delayMs = 1000) {
  let unsubscribe: (() => void) | undefined;
  const run = () => {
    const state = useAccountStore.getState();
    if (state.loading || state.refreshingAll || state.refreshingIds.length > 0) {
      unsubscribe ??= useAccountStore.subscribe(run);
      return;
    }
    unsubscribe?.();
    const eligible = state.accounts.filter((a) => a.auth_mode !== "apikey");
    if (accountId) {
      if (eligible.some((a) => a.id === accountId)) void state.refreshQuota(accountId, true);
    } else if (eligible.length) {
      void state.refreshAllQuotas(true);
    }
  };
  const timer = delayMs ? window.setTimeout(run, delayMs) : undefined;
  if (!delayMs) run();
  return () => {
    window.clearTimeout(timer);
    unsubscribe?.();
  };
}
