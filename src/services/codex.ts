import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  AppConfig,
  CodexAccount,
  CodexQuota,
  OAuthStartResult,
  StorageInfo,
  SwitchProgress,
} from "../types/codex";

export const codexApi = {
  listAccounts: () => invoke<CodexAccount[]>("list_accounts"),
  getCurrentAccount: () => invoke<CodexAccount | null>("get_current_account"),
  switchAccount: (accountId: string, launchAfterSwitch?: boolean) =>
    invoke<CodexAccount>("switch_account", {
      accountId,
      launchAfterSwitch: launchAfterSwitch ?? null,
    }),
  addAccountWithToken: (
    accessToken: string,
    refreshToken?: string,
    idToken?: string,
    email?: string,
  ) =>
    invoke<CodexAccount>("add_account_with_token", {
      accessToken,
      refreshToken: refreshToken || null,
      idToken: idToken || null,
      email: email || null,
    }),
  addAccountWithApiKey: (
    apiKey: string,
    email?: string,
    apiBaseUrl?: string,
  ) =>
    invoke<CodexAccount>("add_account_with_api_key", {
      apiKey,
      email: email || null,
      apiBaseUrl: apiBaseUrl || null,
    }),
  importAuthJson: (jsonContent: string, email?: string) =>
    invoke<CodexAccount>("import_auth_json", { jsonContent, email: email || null }),
  importFromLocal: () => invoke<CodexAccount>("import_from_local"),
  exportAccounts: () => invoke<string>("export_accounts"),
  updateAccount: (
    accountId: string,
    patch: { email?: string; accountName?: string; tags?: string[] },
  ) => invoke<CodexAccount>("update_account", { accountId, ...patch }),
  deleteAccount: (accountId: string) =>
    invoke<void>("delete_account", { accountId }),
  refreshQuota: (accountId: string) =>
    invoke<CodexQuota>("refresh_quota", { accountId }),
  refreshAllQuotas: () =>
    invoke<Array<{ id: string; ok: boolean; quota?: CodexQuota; error?: string }>>(
      "refresh_all_quotas",
    ),
  oauthStart: () => invoke<OAuthStartResult>("oauth_start"),
  oauthCancel: () => invoke<void>("oauth_cancel"),
  getConfig: () => invoke<AppConfig>("get_config"),
  restoreDefaultWindowSize: () => invoke<void>("restore_default_window_size"),
  saveConfig: (config: AppConfig) => invoke<void>("save_config", { config }),
  resolveClose: (decision: "tray" | "quit", remember: boolean) =>
    invoke<void>("resolve_close", { decision, remember }),
  getStorageInfo: () => invoke<StorageInfo>("get_storage_info"),
  openDataFolder: () => invoke<void>("open_data_folder"),
  restartCodex: () => invoke<void>("restart_codex"),
  stopCodex: () => invoke<number>("stop_codex"),
};

export function listenSwitchProgress(
  handler: (progress: SwitchProgress) => void,
): Promise<() => void> {
  return listen<SwitchProgress>("codex:switch-progress", (event) =>
    handler(event.payload),
  );
}

export function listenOAuthComplete(
  handler: (payload: { success: boolean; account?: CodexAccount; error?: string }) => void,
): Promise<() => void> {
  return listen<{ success: boolean; account?: CodexAccount; error?: string }>(
    "codex:oauth-complete",
    (event) => handler(event.payload),
  );
}

export function listenCloseRequest(handler: () => void): Promise<() => void> {
  return listen<null>("codex:close-request", () => handler());
}
