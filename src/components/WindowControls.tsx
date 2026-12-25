import { useEffect, useState } from "react";
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Copy, Minus, Scaling, Square, X } from "lucide-react";
import { codexApi } from "../services/codex";
import { useAccountStore } from "../stores/useAccountStore";

const main = isTauri() && !/Macintosh/.test(navigator.userAgent) ? getCurrentWindow() : null;

export function WindowControls({ t }: { t: (key: string) => string }) {
  const [maximized, setMaximized] = useState(false);
  const notify = useAccountStore((s) => s.notify);
  useEffect(() => {
    if (!main) return;
    let active = true;
    const sync = async () => {
      const value = await main.isMaximized();
      if (active) setMaximized(value);
    };
    void sync();
    const stop = main.onResized(sync);
    return () => { active = false; void stop.then((dispose) => dispose()); };
  }, []);
  if (!main) return null;
  const zoom = t(maximized ? "window.restore" : "window.maximize");
  return (
    <header className="window-bar">
      <div data-tauri-drag-region />
      <button title={t("window.minimize")} aria-label={t("window.minimize")} onClick={() => void main.minimize()}>
        <Minus size={15} />
      </button>
      <button
        title={t("window.defaultSize")}
        aria-label={t("window.defaultSize")}
        onClick={() => void codexApi.restoreDefaultWindowSize().catch((error) => notify(String(error), "error"))}
      >
        <Scaling size={14} />
      </button>
      <button title={zoom} aria-label={zoom} onClick={() => void main.toggleMaximize()}>
        {maximized ? <Copy size={12} /> : <Square size={12} />}
      </button>
      <button title={t("window.close")} aria-label={t("window.close")} onClick={() => void main.close()}>
        <X size={15} />
      </button>
    </header>
  );
}
