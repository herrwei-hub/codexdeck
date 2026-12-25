import { Info, Settings, UserRound } from "lucide-react";
import logo from "../assets/logo.svg";
import type { PageKey } from "../types/codex";

interface Props {
  page: PageKey;
  onNavigate: (page: PageKey) => void;
  t: (key: string) => string;
}

export function Sidebar({ page, onNavigate, t }: Props) {
  const items: Array<{ key: PageKey; icon: typeof UserRound; label: string }> = [
    { key: "accounts", icon: UserRound, label: t("nav.accounts") },
    { key: "settings", icon: Settings, label: t("nav.settings") },
    { key: "about", icon: Info, label: t("nav.about") },
  ];

  return (
    <aside className="sidebar">
      <div className="brand" title="CodexDeck">
        <img src={logo} alt="CodexDeck" width={44} height={44} />
        <span>DECK</span>
      </div>
      {items.map(({ key, icon: Icon, label }) => (
        <button
          key={key}
          className={`nav-btn ${page === key ? "active" : ""}`}
          onClick={() => onNavigate(key)}
          title={label}
          aria-label={label}
          aria-current={page === key ? "page" : undefined}
        >
          <Icon size={key === "about" ? 15 : 17} strokeWidth={1.7} />
          <span className="nav-label">{label}</span>
        </button>
      ))}
    </aside>
  );
}
