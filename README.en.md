<p align="center">
  <img src="src/assets/logo.svg" width="80" height="80" alt="">
</p>

<h1 align="center">CodexDeck</h1>

<p align="center"><a href="README.md">简体中文</a> · <strong>English</strong></p>

<p align="center">A lightweight account switcher for Codex</p>

<p align="center">
  <a href="https://github.com/herrwei-hub/codexdeck/releases">Download for Windows</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="https://github.com/herrwei-hub/codexdeck/issues">Report an issue</a> ·
  <a href="LICENSE.txt">CC BY-NC-SA 4.0</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/home-en-dark.png">
  <img src="docs/images/home-en-light.png" alt="CodexDeck dashboard showing the active account, subscription days left, remaining five-hour and weekly quotas, SkyDive trial time, and account switching controls">
</picture>

*The screenshot uses masked sample accounts and simulated quota data.*

## Quick start

1. Download either the EXE or MSI installer for Windows x64 from [Releases](https://github.com/herrwei-hub/codexdeck/releases).
2. Open CodexDeck and click **Add Account** in the upper right. Sign in to ChatGPT in your browser, import local credentials or an account JSON file, or enter a token or API key.
3. Install Codex Desktop or Codex CLI, then select it under **Settings → Client to launch**. If CodexDeck cannot find the desktop app on Windows, select its executable under **Desktop app path**.
4. Click **Switch** next to an account. Review the account and its remaining quota, then choose **Switch** or **Switch & Launch**.

> [!IMPORTANT]
> Switching accounts closes the running Codex client and updates its local credentials. Save your work and wait for active tasks to finish before switching.

## Accounts and quotas

- **Remaining quota** appears as a percentage for both the five-hour and weekly limits, alongside their reset times. Search by email or alias, or filter for available accounts, exhausted quotas, or accounts that need a new sign-in.
- **Account order** defaults to the order in which you added accounts. You can sort by email or alias in Settings. Switching accounts keeps the list in place.
- **Subscription time** appears when an expiration date is available. CodexDeck shows days remaining, then hours during the final day. Hover over the countdown to see the expiration date.
- **SkyDive** uses a teal progress bar. For accounts marked as trials, CodexDeck estimates the remaining time using a 60-minute allowance. You can hide SkyDive in Settings.
- **API key accounts** support switching. ChatGPT subscription quotas do not apply to them.

Quotas refresh automatically. Click **Refresh Quota** to update all ChatGPT accounts, or use the refresh button next to a single account.

## Window and appearance

Opening CodexDeck again brings the existing window to the front, even if you minimized it or sent it to the system tray.

Choose a light or dark theme, or follow your system settings. CodexDeck remembers the last window size on startup. To save a preferred size, resize the window and click **Save current size** under **Settings → Default window size**. Use the size button between Minimize and Maximize to restore it.

## Local data and privacy

CodexDeck encrypts account details on your device. The local account index includes email addresses. The app contacts online services to sign in, check quotas, and refresh credentials.

Keep your account data directory, key files, `auth.json`, and exported account JSON files private. Before reporting an issue, redact email addresses, account IDs, local paths, and credentials from screenshots and logs.

## Run from source

CodexDeck uses React, TypeScript, Vite, and Tauri 2. Install Node.js, npm, Rust, and the system dependencies for Tauri 2. Then run these commands from the project root.

```sh
npm ci
npm run tauri:dev
```

| Command | Purpose |
| --- | --- |
| `npm run build` | Type-check and build the frontend |
| `cargo test --workspace --locked` | Run the Rust workspace tests |
| `npm run tauri -- build` | Build the desktop app and installers |

## Credits and license

CodexDeck is based on [Cockpit Tools v1.6.6](https://github.com/jlcodes99/cockpit-tools/tree/v1.6.6). It focuses on managing multiple Codex accounts and redesigns the dashboard, quota display, and account switching on Windows. Thanks to [jlcodes99](https://github.com/jlcodes99) and everyone who contributed to [Cockpit Tools](https://github.com/jlcodes99/cockpit-tools).

CodexDeck retains the upstream [CC BY-NC-SA 4.0](LICENSE.txt) license for noncommercial use only. When sharing or adapting the project, give credit, indicate any changes, and distribute adaptations under the same license. Third-party dependencies and assets retain their respective licenses.

CodexDeck is an independent project unaffiliated with OpenAI. Contact the author at [javake@yeah.net](mailto:javake@yeah.net).
