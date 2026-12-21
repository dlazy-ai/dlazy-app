<div align="center">

<img src="public/dlazy.svg" alt="dlazy" width="72">

# dlazy Desktop

[![Desktop builds](https://img.shields.io/github/actions/workflow/status/dlazy-ai/dlazy-app/release.yml?label=installers&style=flat-square)](https://github.com/dlazy-ai/dlazy-app/actions/workflows/release.yml)
[![Latest release](https://img.shields.io/github/v/release/dlazy-ai/dlazy-app?label=release&style=flat-square)](https://github.com/dlazy-ai/dlazy-app/releases/latest)

### Connect your local AI tools to dlazy

**English** · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md)

[**Download for desktop**](https://dlazy.com/en/desktop) · [User guide](https://dlazy.com/en/docs/desktop) · [Website](https://dlazy.com)

</div>

---

## Contents

- [How it works](#how-it-works)
- [Features](#features)
- [Download and install](#download-and-install)
- [Connect your first tool](#connect-your-first-tool)
- [API keys and restoring settings](#api-keys-and-restoring-settings)
- [Developers](#developers)

## How it works

Choose a team and an API key. dlazy Desktop writes the gateway URL and key to the local settings of tools like Claude Code, Codex CLI and Gemini CLI. Keep working in your usual tools. Usage is billed to the selected team's balance. Click **Restore** to switch back to your previous settings.

## Features

| Feature | What you can do |
| --- | --- |
| AI tools | See which tools are installed and manage keys for each one. For Claude Code, Codex CLI and Gemini CLI, keep the current model settings or pick a model. |
| Instructions, MCP and skills | Save instructions, MCP servers and skills in one place and choose which tools use them. |
| Local sessions | Search Claude Code, Codex and Gemini CLI conversations, export Markdown or resume a session in the terminal. The app reads session content locally. |
| Local usage | Group token counts from session logs by tool, model or project and see input, output and cache usage. |

**The tray shows usage from your dlazy account.** On macOS and Windows, hover over the icon to see the team balance, connected tools and your requests, spend and tokens over the past 24 hours. Closing the window leaves the app in the tray. Click the icon to reopen it or quit from the top right of the hover panel. On Linux, use the tray menu to open or quit dlazy.

## Download and install

The [download page](https://dlazy.com/en/desktop) detects your OS. You can also download the latest stable release directly below.

| Platform | Installer | Installation and updates |
| --- | --- | --- |
| macOS (Apple silicon and Intel) | [DMG](https://dlazy.com/api/desktop/download/mac) | Open the disk image and drag dlazy to Applications before launching it so automatic updates work. |
| Windows 10 / 11 (64-bit) | [EXE](https://dlazy.com/api/desktop/download/windows) · [MSI](https://dlazy.com/api/desktop/download/windows-msi) | Use EXE for silent updates. MSI suits managed deployments and prompts for permission during updates. |
| Linux (x86_64 desktop) | [AppImage](https://dlazy.com/api/desktop/download/linux-appimage) · [DEB](https://dlazy.com/api/desktop/download/linux-deb) | Make the AppImage executable to run it with automatic updates. On Debian or Ubuntu, you can also install the DEB and download each upgrade manually. |

Automatic updates are on by default. The app checks 10 seconds after launch and every 30 minutes afterwards. It downloads the installer in the background, verifies its size and SHA-256, then waits until the window is hidden in the tray to install and restart. In **Settings**, you can retry a failed installation, disable updates, follow the system language or choose from the same 10 languages as the web app.

## Connect your first tool

1. Click **Sign in with browser**, authorize access and return to the app.
2. Find an installed tool and click **Connect**.
3. Select a team and an active API key you created. If you need a key, click **Create on the web**, then return and refresh the list.
4. Choose your model settings, click **Connect** and restart the tool. Some tools require selecting dlazy in their model menu. For Antigravity CLI, click **Launch** in the desktop app to load the settings.

## API keys and restoring settings

- Click **Change** to switch keys. If the change fails, the previous connection stays active.
- Click **Restore** to remove the key the app wrote. If the configuration file has changed since you connected, the app asks for confirmation first.
- ChatGPT Desktop and Codex CLI share `~/.codex`. Connecting or restoring either affects both.
- **Signing out leaves configured keys active.** Click **Restore** for each tool to stop using its key. You can do this after signing out.

---

## Developers

### Local development and testing

Install Node.js 22.13 or later, pnpm 11.8.0, Rust and the Tauri build dependencies for your platform. From the desktop repository root, run the following commands.

```sh
pnpm install --frozen-lockfile
pnpm dev
```

| Command | Purpose |
| --- | --- |
| `pnpm typecheck` | Check frontend TypeScript types |
| `cargo test --locked --manifest-path src-tauri/Cargo.toml` | Run Rust tests, including configuration writes and restores |
| `pnpm build` | Build installers for your platform |

The app connects to dlazy.com by default. For local testing, start the web app and backend, then run `DLAZY_DESKTOP_ORIGIN=http://localhost:5180 pnpm dev`. Production requires the web authorization page and backend APIs. The backend applies database migrations at startup.

<details>
<summary>Languages, tray and update APIs</summary>

- The app stores language and update preferences in `settings.json` in the app data directory. Components use `t("中文", "English")`. For new user-facing Rust messages, add English translations in `src/i18n.ts` and update the dictionaries in `src/messages/`.
- The tray reads account usage from `GET /api/desktop/summary`.
- `GET /api/desktop/release` returns installer URLs, sizes and SHA-256 hashes for the latest stable release. The backend accesses the release repository using `DESKTOP_RELEASE_REPO` and optionally `DESKTOP_RELEASE_GITHUB_TOKEN`.
- `GET /api/desktop/download/{platform}` points to the latest installer. `GET /api/desktop/download/{tag}/{name}` proxies a specific release file.

</details>

### Publishing installers

1. On `main`, match and commit the app version in `package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and `src-tauri/Cargo.lock`.
2. Sign in to GitHub CLI on the release machine with permission to trigger Asale Actions and upload dlazy release assets. Run `pnpm release` to check versions and push `main` and the `vX.Y.Z` tag.
3. The script waits for both workflows and collects installers in a draft dlazy release. This repo's `Desktop installers` builds Linux packages. In `asale-ai/asale`, `Sign dlazy installers` builds Windows and macOS packages from the specified tag and commit. Windows uses Azure Artifact Signing. macOS uses Developer ID signing, Apple notarization and Gatekeeper verification.
4. Test on real devices before publishing the stable release. Update checks skip drafts and prereleases.

If interrupted after pushing the tag, resume with `bash scripts/finish-release.sh vX.Y.Z`. To reuse a successful Asale signing run, use `bash scripts/finish-release.sh vX.Y.Z ASALE_RUN_ID`. Both commands only update the draft.

Before signing for the first time, configure these GitHub Actions settings in `asale-ai/asale`. Asale Client and dlazy for Windows share them.

| GitHub setting | Names |
| --- | --- |
| Secrets | `AZURE_CLIENT_ID`、`AZURE_CLIENT_SECRET`、`AZURE_TENANT_ID` |
| Variables | `AZURE_ARTIFACT_SIGNING_ENDPOINT`、`AZURE_ARTIFACT_SIGNING_ACCOUNT`、`AZURE_ARTIFACT_SIGNING_CERTIFICATE_PROFILE` |

Give the Azure service principal the Artifact Signing Certificate Profile Signer role on the public trust certificate profile. CI stops if signing settings are missing or any installer lacks a valid signature or timestamp. After installing dependencies, test packaging locally on Windows with `pwsh scripts/package-windows.ps1 -NoSign`.
