import type { ComponentPropsWithoutRef } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  ArrowDownAZ, AppWindow, ChevronDown, FolderOpen, Languages, Monitor, Moon, Palette,
  Scaling, ShieldCheck, Sun, Terminal, type LucideIcon,
} from "lucide-react";
import { codexApi } from "../services/codex";
import { useAccountStore } from "../stores/useAccountStore";

interface Props {
  t: (key: string) => string;
}

function SettingSelect({
  icon: Icon, ...props
}: ComponentPropsWithoutRef<"select"> & { icon: LucideIcon }) {
  return (
    <div className="setting-select">
      <Icon size={16} aria-hidden="true" />
      <select {...props} />
      <ChevronDown size={15} aria-hidden="true" />
    </div>
  );
}

export function SettingsPage({ t }: Props) {
  const config = useAccountStore((s) => s.config);
  const info = useAccountStore((s) => s.storageInfo);
  const saveConfig = useAccountStore((s) => s.saveConfig);
  const notify = useAccountStore((s) => s.notify);
  const savedSize = config.defaultWindowSize;
  const rememberSize = async () => {
    try {
      const win = getCurrentWindow();
      if (await win.isMaximized() || await win.isFullscreen()) {
        notify(t("settings.restoreFirst"), "info");
        return;
      }
      const size = (await win.innerSize()).toLogical(await win.scaleFactor());
      const width = Math.round(size.width);
      const height = Math.round(size.height);
      await saveConfig({ defaultWindowSize: { width, height } }, t("settings.sizeSaved"));
    } catch (error) {
      notify(String(error), "error");
    }
  };
  const chooseDesktop = async () => {
    try {
      const file = await open({
        title: t("settings.desktopPath"),
        filters: [{ name: "Codex Desktop", extensions: ["exe"] }],
      });
      if (file) await saveConfig({ codexAppPath: file });
    } catch (error) {
      notify(String(error), "error");
    }
  };

  return (
    <div className="content">
      <div className="page-header">
        <div>
          <div className="eyebrow">CODEXDECK / SETTINGS</div>
          <h1 className="page-title">{t("settings.title")}</h1>
          <p className="page-subtitle">{t("settings.subtitle")}</p>
        </div>
      </div>

      <div className="section-card">
        <h3 className="section-title">{t("settings.title")}</h3>
        <div className="setting-row">
          <div>
            <div className="setting-name">{t("settings.launchOnSwitch")}</div>
            <div className="setting-desc">{t("settings.launchOnSwitchDesc")}</div>
          </div>
          <input
            type="checkbox"
            aria-label={t("settings.launchOnSwitch")}
            checked={config.launchOnSwitch}
            onChange={(e) => void saveConfig({ launchOnSwitch: e.target.checked })}
            style={{ width: 17, height: 17, accentColor: "var(--accent)" }}
          />
        </div>
        <div className="setting-row">
          <div>
            <div className="setting-name">{t("settings.sort")}</div>
          </div>
          <SettingSelect
            icon={ArrowDownAZ}
            aria-label={t("settings.sort")}
            value={config.accountSort}
            onChange={(e) => void saveConfig({ accountSort: e.target.value as typeof config.accountSort })}
          >
            {(["email", "added", "alias"] as const).map((key) => (
              <option key={key} value={key}>{t(`settings.sort.${key}`)}</option>
            ))}
          </SettingSelect>
        </div>
        <div className="setting-row">
          <div>
            <div className="setting-name">{t("settings.sky")}</div>
            <div className="setting-desc">{t("settings.skyDesc")}</div>
          </div>
          <input
            type="checkbox"
            aria-label={t("settings.sky")}
            checked={config.showSkydive}
            onChange={(e) => void saveConfig({ showSkydive: e.target.checked })}
            style={{ width: 17, height: 17, accentColor: "var(--accent)" }}
          />
        </div>
        <div className="setting-row">
          <div>
            <div className="setting-name">{t("settings.launchMode")}</div>
            <div className="setting-desc">{t("settings.launchModeDesc")}</div>
          </div>
          <SettingSelect
            icon={config.launchMode === "cli" ? Terminal : Monitor}
            aria-label={t("settings.launchMode")}
            value={config.launchMode}
            onChange={(e) => void saveConfig({ launchMode: e.target.value as typeof config.launchMode })}
          >
            <option value="desktop">{t("settings.launchMode.desktop")}</option>
            <option value="cli">{t("settings.launchMode.cli")}</option>
          </SettingSelect>
        </div>
        {config.launchMode === "desktop" && /Windows/i.test(navigator.userAgent) && (
          <div className="setting-row">
            <div style={{ minWidth: 0 }}>
              <div className="setting-name">{t("settings.desktopPath")}</div>
              <div className="setting-desc truncate" title={config.codexAppPath}>
                {config.codexAppPath || t("settings.autoDetect")}
              </div>
            </div>
            <div className="header-actions">
              {config.codexAppPath && (
                <button className="btn" onClick={() => void saveConfig({ codexAppPath: "" })}>
                  {t("settings.resetPath")}
                </button>
              )}
              <button className="btn" onClick={chooseDesktop}>
                <FolderOpen size={14} /> {t("settings.browse")}
              </button>
            </div>
          </div>
        )}
        <div className="setting-row">
          <div>
            <div className="setting-name">
              {t("settings.defaultSize")}{savedSize && ` · ${savedSize.width} × ${savedSize.height}`}
            </div>
            <div className="setting-desc">{t("settings.defaultSizeDesc")}</div>
          </div>
          <button className="btn" onClick={() => void rememberSize()}>
            <Scaling size={15} /> {t("settings.rememberSize")}
          </button>
        </div>
        <div className="setting-row">
          <div>
            <div className="setting-name">{t("settings.closeBehavior")}</div>
            <div className="setting-desc">{t("settings.closeBehaviorDesc")}</div>
          </div>
          <SettingSelect
            icon={AppWindow}
            aria-label={t("settings.closeBehavior")}
            value={config.closeBehavior}
            onChange={(e) => void saveConfig({ closeBehavior: e.target.value as typeof config.closeBehavior })}
          >
            <option value="ask">{t("settings.closeBehavior.ask")}</option>
            <option value="tray">{t("settings.closeBehavior.tray")}</option>
            <option value="quit">{t("settings.closeBehavior.quit")}</option>
          </SettingSelect>
        </div>
        <div className="setting-row">
          <div>
            <div className="setting-name">{t("settings.authStore")}</div>
            <div className="setting-desc">{t("settings.authStoreDesc")}</div>
          </div>
          <SettingSelect
            icon={ShieldCheck}
            aria-label={t("settings.authStore")}
            value={config.authStore}
            onChange={(e) => void saveConfig({ authStore: e.target.value as typeof config.authStore })}
          >
            <option value="auto">Auto</option>
            <option value="file">auth.json</option>
            <option value="keyring">Keyring</option>
          </SettingSelect>
        </div>
        <div className="setting-row">
          <div>
            <div className="setting-name">{t("settings.language")}</div>
          </div>
          <SettingSelect
            icon={Languages}
            aria-label={t("settings.language")}
            value={config.language}
            onChange={(e) => void saveConfig({ language: e.target.value as typeof config.language })}
          >
            <option value="zh-CN">简体中文</option>
            <option value="en">English</option>
          </SettingSelect>
        </div>
        <div className="setting-row">
          <div>
            <div className="setting-name">{t("settings.theme")}</div>
            <div className="setting-desc">{t("settings.themeDesc")}</div>
          </div>
          <SettingSelect
            icon={config.theme === "light" ? Sun : config.theme === "dark" ? Moon : Palette}
            aria-label={t("settings.theme")}
            value={config.theme}
            onChange={(e) => void saveConfig({ theme: e.target.value as typeof config.theme })}
          >
            <option value="system">{t("settings.theme.system")}</option>
            <option value="dark">{t("settings.theme.dark")}</option>
            <option value="light">{t("settings.theme.light")}</option>
          </SettingSelect>
        </div>
      </div>

      <div className="section-card">
        <h3 className="section-title">{t("settings.dataDir")}</h3>
        <div className="info-line">{t("settings.dataDir")}: {info?.dataDir ?? "-"}</div>
        <div className="info-line">{t("settings.codexHome")}: {info?.codexHome ?? "-"}</div>
        <div style={{ marginTop: 14 }}>
          <button
            className="btn"
            onClick={() => codexApi.openDataFolder().catch((err) => notify(String(err), "error"))}
          >
            <FolderOpen size={14} /> {t("settings.openDataFolder")}
          </button>
        </div>
      </div>
    </div>
  );
}
