import { isTauri } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { ArrowUpRight, Github, Mail } from "lucide-react";
import type { MouseEvent } from "react";
import { version } from "../../package.json";
import { useAccountStore } from "../stores/useAccountStore";

const repository = "https://github.com/herrwei-hub/codexdeck";
const upstream = "https://github.com/jlcodes99/cockpit-tools";
const license = "https://creativecommons.org/licenses/by-nc-sa/4.0/";
const email = "javake@yeah.net";

interface Props {
  t: (key: string) => string;
}

export function AboutPage({ t }: Props) {
  const notify = useAccountStore((s) => s.notify);
  const openLink = (event: MouseEvent<HTMLAnchorElement>) => {
    if (!isTauri()) return;
    event.preventDefault();
    void openUrl(event.currentTarget.href).catch((error) => notify(String(error), "error"));
  };

  return (
    <div className="content">
      <div className="page-header">
        <div>
          <div className="eyebrow">CODEXDECK / ABOUT</div>
          <h1 className="page-title">{t("about.title")}</h1>
          <p className="page-subtitle">{t("about.subtitle")}</p>
        </div>
      </div>
      <div className="section-card about-card">
        <p>{t("about.desc")}</p>
        <div className="info-line about-license">
          Version {version} · <a href={license} target="_blank" rel="noreferrer" onClick={openLink}>
            CC BY-NC-SA 4.0
          </a> · {t("about.license")}
        </div>
        <div className="info-line">{t("about.storage")}</div>
        <div className="about-contact">
          <Github size={16} aria-hidden="true" />
          <span>{t("about.repository")}</span>
          <a href={repository} target="_blank" rel="noreferrer" onClick={openLink}>
            {repository} <ArrowUpRight size={15} aria-hidden="true" />
          </a>
        </div>
        <div className="about-contact">
          <Mail size={16} aria-hidden="true" />
          <span>{t("about.contact")}</span>
          <a href={`mailto:${email}`} onClick={openLink}>{email}</a>
        </div>
      </div>
      <div className="section-card about-card">
        <h3 className="section-title"><Github size={17} aria-hidden="true" />{t("about.credits")}</h3>
        <p>{t("about.thanks")}</p>
        <a href={upstream} target="_blank" rel="noreferrer" onClick={openLink}>
          {upstream} <ArrowUpRight size={15} aria-hidden="true" />
        </a>
      </div>
    </div>
  );
}
