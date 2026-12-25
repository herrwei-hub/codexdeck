import type { StorageInfo } from "../types/codex";

interface Props {
  info: StorageInfo | null;
  accountCount: number;
  t: (key: string) => string;
}

export function StatusStrip({ info, accountCount, t }: Props) {
  return (
    <div className="status-strip">
      <span className="engine">
        ENGINE <span className="value">READY</span>
      </span>
      <span className="profile">
        {t("status.profile")}
        <span className="value" title={info?.codexHome}>{info?.codexHome ?? "~/.codex"}</span>
      </span>
      <span>
        {t("status.accounts")}
        <span className="value">{String(accountCount).padStart(2, "0")}</span>
      </span>
      <span className="right">
        {t("status.authStore")}
        <span className="value">{info?.authStore ?? "file"}</span>
      </span>
    </div>
  );
}
