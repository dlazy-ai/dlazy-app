<div align="center">

<img src="public/dlazy.svg" alt="dlazy" width="72">

# dlazy 桌面版

[![桌面建置](https://img.shields.io/github/actions/workflow/status/dlazy-ai/dlazy-app/release.yml?label=installers&style=flat-square)](https://github.com/dlazy-ai/dlazy-app/actions/workflows/release.yml)
[![最新版本](https://img.shields.io/github/v/release/dlazy-ai/dlazy-app?label=release&style=flat-square)](https://github.com/dlazy-ai/dlazy-app/releases/latest)

### 把本機的 AI 工具連線至 dlazy

[English](README.md) · [简体中文](README.zh-CN.md) · **繁體中文** · [日本語](README.ja.md)

[**下載桌面版**](https://dlazy.com/zh-TW/desktop) · [使用指南](https://dlazy.com/zh-TW/docs/desktop) · [官網](https://dlazy.com)

</div>

---

## 目錄

- [這是什麼](#這是什麼)
- [功能](#功能)
- [下載與安裝](#下載與安裝)
- [首次連線](#首次連線)
- [金鑰與設定還原](#金鑰與設定還原)
- [開發者](#開發者)

## 這是什麼

選好團隊和 API Key，dlazy 桌面版就會把閘道網址和金鑰寫進 Claude Code、Codex CLI、Gemini CLI 等工具的本機設定。你可以繼續在原來的工具裡工作，呼叫費用按量從所選團隊的餘額中扣除。需要切回原設定時，在桌面版裡按一下「還原」即可。

## 功能

| 功能 | 可以做什麼 |
| --- | --- |
| AI 工具 | 查看已安裝的工具，為各工具建立連線或更換 Key。Claude Code、Codex CLI 和 Gemini CLI 可以保留原有模型設定，也可以指定模型。 |
| 指令、MCP 與技能 | 在一處儲存常用指令、MCP 服務和技能，再選擇哪些工具使用它們。 |
| 本機工作階段 | 搜尋 Claude Code、Codex 和 Gemini CLI 留在本機的對話，匯出 Markdown，或在終端機繼續工作階段。工作階段內容僅在本機讀取。 |
| 本機用量 | 按工具、模型或專案匯總工作階段記錄中的 Token 用量，查看輸入、輸出和快取明細。 |

**系統匣裡的用量來自 dlazy 帳號。** 在 macOS 和 Windows 上，將滑鼠移到系統匣圖示，即可查看目前團隊餘額、你最近 24 小時的請求數、花費和 Token 數，以及已連線的工具。關閉主視窗後程式會留在系統匣，按一下圖示可重新開啟，浮動面板右上角可以退出。Linux 使用系統匣選單裡的「開啟 dlazy」和「退出」。

## 下載與安裝

官網下載頁會偵測目前系統，也可以從下表直接取得最新正式版。[開啟下載頁](https://dlazy.com/zh-TW/desktop)

| 平台 | 安裝檔 | 安裝與更新 |
| --- | --- | --- |
| macOS（Apple 晶片 / Intel 通用） | [DMG](https://dlazy.com/api/desktop/download/mac) | 開啟磁碟映像，把 dlazy 拖進「應用程式」後再啟動，以便自動更新。 |
| Windows 10 / 11（64 位元） | [EXE](https://dlazy.com/api/desktop/download/windows) · [MSI](https://dlazy.com/api/desktop/download/windows-msi) | 推薦 EXE，支援靜默更新。統一部署可選 MSI，更新時系統會請求權限。 |
| Linux（x86_64 桌面環境） | [AppImage](https://dlazy.com/api/desktop/download/linux-appimage) · [DEB](https://dlazy.com/api/desktop/download/linux-deb) | 給 AppImage 加入執行權限後即可執行並自動更新。Debian / Ubuntu 也可安裝 DEB，升級時重新下載安裝檔。 |

自動更新預設開啟。桌面版在啟動 10 秒後檢查新版本，之後每 30 分鐘檢查一次。安裝檔在背景下載並驗證大小和 SHA-256，主視窗收進系統匣後才安裝並重新啟動。若某一版本自動安裝失敗，可在「設定」裡手動重試。這裡也可以關閉自動更新，或讓介面語言跟隨系統，或從與網頁版相同的 10 種語言中選擇。

## 首次連線

1. 開啟桌面版，按一下「在瀏覽器登入」，在瀏覽器裡完成授權後回到桌面版。
2. 找到要連線的本機工具並按一下「一鍵綁定」。
3. 選擇團隊和你自己建立的可用 API Key。還沒有 Key 時，按一下「去網頁建立」，建立後回到桌面版重新整理清單。
4. 選擇模型設定，按一下「一鍵綁定」，然後重新啟動工具。部分工具需要在自己的模型選單裡選擇 dlazy。Antigravity CLI 請從桌面版按一下「啟動」，以載入連線設定。

## 金鑰與設定還原

- **更換金鑰**　在已連線的工具上按一下「更換」。如果更換失敗，工具仍使用原來的連線設定。
- **還原設定**　按一下「還原」可移除桌面版寫入的金鑰。如果連線後設定檔又被修改過，桌面版會先請你確認。
- **共用設定**　ChatGPT Desktop 與 Codex CLI 共用 `~/.codex`。連線或還原其中一個，會同時影響另一個。
- **登出**　已經連線的工具會繼續使用寫入的 Key。要停止使用，請逐個按一下「還原」，登出後也可以操作。

---

## 開發者

### 本機執行與驗證

準備 Node.js 22.13 或更高版本、pnpm 11.8.0、Rust 工具鏈及目前平台的 Tauri 建置依賴。在桌面版儲存庫根目錄執行以下命令。

```sh
pnpm install --frozen-lockfile
pnpm dev
```

| 命令 | 用途 |
| --- | --- |
| `pnpm typecheck` | 檢查前端 TypeScript 類型 |
| `cargo test --locked --manifest-path src-tauri/Cargo.toml` | 執行 Rust 測試，驗證工具設定寫入與還原等行為 |
| `pnpm build` | 建置目前平台的安裝檔 |

桌面版預設連接 dlazy.com。本機整合測試時，先啟動 Web 和後端，再執行 `DLAZY_DESKTOP_ORIGIN=http://localhost:5180 pnpm dev`。生產部署需要網頁登入授權頁和後端 API，後端啟動時會執行資料庫遷移。

<details>
<summary>語言、系統匣與更新 API</summary>

- 語言和更新偏好儲存在應用資料目錄的 `settings.json`。元件使用 `t("中文", "English")`，新增面向使用者的 Rust 訊息時，在 `src/i18n.ts` 補上英文翻譯，並同步更新 `src/messages/` 下的語言詞典。
- 系統匣面板從 `GET /api/desktop/summary` 取得帳號用量摘要。
- `GET /api/desktop/release` 回傳最新正式版各安裝檔的網址、大小和 SHA-256。後端用 `DESKTOP_RELEASE_REPO` 和可選的 `DESKTOP_RELEASE_GITHUB_TOKEN` 存取發佈儲存庫。
- `GET /api/desktop/download/{platform}` 指向該平台的最新安裝檔，`GET /api/desktop/download/{tag}/{name}` 可中轉指定版本的檔案。

</details>

### 發佈安裝檔

1. 在 `main` 上同步並提交 `package.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml` 和 `src-tauri/Cargo.lock` 中的應用程式版本。
2. 在發佈機登入 GitHub CLI，使用可觸發 Asale Actions 並上傳 dlazy Release 的帳號。執行 `pnpm release`，指令碼會驗證版本並推送 `main` 和 `vX.Y.Z` 標籤。
3. 指令碼會等待兩邊建置完成，將安裝檔收集到 dlazy 的發佈草稿。本儲存庫的 `Desktop installers` 工作流程建置 Linux 安裝檔。`asale-ai/asale` 的 `Sign dlazy installers` 工作流程從指定標籤和提交建置 Windows 和 macOS 安裝檔。Windows 使用 Azure Artifact Signing，macOS 使用 Developer ID 簽署、完成 Apple 公證並驗證 Gatekeeper。
4. 實機驗證後發佈正式 Release，已安裝的桌面版才會收到更新。草稿和預發佈版均不參與更新檢查。

標籤已推送但流程中斷時，執行 `bash scripts/finish-release.sh vX.Y.Z` 繼續。要沿用已成功的 Asale 簽署作業，可執行 `bash scripts/finish-release.sh vX.Y.Z ASALE_RUN_ID`。兩個命令都只更新草稿。

在首次簽署之前，在 `asale-ai/asale` 的 GitHub Actions 設定中加入以下項目。dlazy Windows 和 Asale Client 共用這些設定。

| GitHub 設定 | 名稱 |
| --- | --- |
| Secrets | `AZURE_CLIENT_ID`、`AZURE_CLIENT_SECRET`、`AZURE_TENANT_ID` |
| Variables | `AZURE_ARTIFACT_SIGNING_ENDPOINT`、`AZURE_ARTIFACT_SIGNING_ACCOUNT`、`AZURE_ARTIFACT_SIGNING_CERTIFICATE_PROFILE` |

Azure 應用程式的服務主體需在對應的公開信任憑證設定檔上擁有 Artifact Signing Certificate Profile Signer 角色。CI 會在簽署設定缺失、任一安裝檔簽署無效或缺少時間戳記時停止。安裝依賴後，可在本機 Windows 上執行 `pwsh scripts/package-windows.ps1 -NoSign` 試打包。
