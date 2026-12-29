export type CodexAuthMode = "oauth" | "apikey";

export interface CodexTokens {
  id_token?: string;
  access_token?: string;
  refresh_token?: string | null;
}

export interface CodexQuota {
  hourly_percentage: number;
  hourly_reset_time: number | null;
  hourly_window_minutes?: number | null;
  weekly_percentage: number;
  weekly_reset_time: number | null;
  weekly_window_minutes?: number | null;
  skydive?: {
    remaining_percent: number;
    is_trial: boolean;
    reset_at?: number | null;
  } | null;
  reset_credits_available?: number | null;
}

export interface CodexQuotaErrorInfo {
  code?: string | null;
  message: string;
}

export interface CodexAccount {
  id: string;
  email: string;
  auth_mode?: CodexAuthMode;
  openai_api_key?: string | null;
  api_base_url?: string | null;
  account_name?: string | null;
  user_id?: string | null;
  account_id?: string | null;
  organization_id?: string | null;
  plan_type?: string | null;
  subscription_active_until?: string | null;
  tokens: CodexTokens;
  token_generation?: number | null;
  token_updated_at?: number | null;
  authorization_status?: string | null;
  requires_reauth?: boolean | null;
  reauth_reason?: string | null;
  quota?: CodexQuota | null;
  quota_error?: CodexQuotaErrorInfo | null;
  usage_updated_at?: number | null;
  tags: string[];
  created_at: number;
  last_used: number;
  last_switched_at?: number | null;
}

export interface AppConfig {
  accountSort: "added" | "email" | "alias";
  defaultWindowSize?: { width: number; height: number } | null;
  showSkydive: boolean;
  launchOnSwitch: boolean;
  launchMode: "desktop" | "cli";
  codexAppPath: string;
  closeBehavior: "ask" | "tray" | "quit";
  authStore: "auto" | "file" | "keyring";
  language: "zh-CN" | "en";
  theme: "system" | "dark" | "light";
}

export interface StorageInfo {
  dataDir: string;
  codexHome: string;
  authStore: string;
  accountCount: number;
}

export interface OAuthStartResult {
  loginId: string;
  authUrl: string;
}

export type SwitchStepId =
  | "credentials"
  | "accessToken"
  | "refreshTokens"
  | "stopRuntime"
  | "writeCredentials"
  | "syncSettings"
  | "startClient";

export type SwitchStepStatus = "pending" | "running" | "completed" | "skipped" | "error";

export interface SwitchProgress {
  accountId: string;
  stage: string;
  status: "running" | "completed" | "error";
  progress: number;
  error?: string | null;
  step?: SwitchStepId | null;
  stepStatus?: SwitchStepStatus | null;
  details?: Record<string, unknown> | null;
  launchMode?: "desktop" | "cli" | null;
}

export type PageKey = "accounts" | "settings" | "about";
