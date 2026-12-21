<div align="center">

<img src="public/dlazy.svg" alt="dlazy" width="72">

# dlazy 桌面版

[![桌面构建](https://img.shields.io/github/actions/workflow/status/dlazy-ai/dlazy-app/release.yml?label=installers&style=flat-square)](https://github.com/dlazy-ai/dlazy-app/actions/workflows/release.yml)
[![最新版本](https://img.shields.io/github/v/release/dlazy-ai/dlazy-app?label=release&style=flat-square)](https://github.com/dlazy-ai/dlazy-app/releases/latest)

### 把本机的 AI 工具接入 dlazy

[English](README.md) · **简体中文** · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md)

[**下载桌面版**](https://dlazy.com/zh/desktop) · [使用指南](https://dlazy.com/zh/docs/desktop) · [官网](https://dlazy.com)

</div>

---

## 目录

- [这是什么](#这是什么)
- [功能](#功能)
- [下载与安装](#下载与安装)
- [首次接入](#首次接入)
- [密钥与配置恢复](#密钥与配置恢复)
- [开发者](#开发者)

## 这是什么

选好团队和 API Key，dlazy 桌面版就会把网关地址和密钥写进 Claude Code、Codex CLI、Gemini CLI 等工具的本机配置。你可以继续在原来的工具里工作，调用费用按量从所选团队的余额中扣除。需要切回原配置时，在桌面版里点击「恢复」即可。

## 功能

| 功能 | 可以做什么 |
| --- | --- |
| AI 工具 | 查看已安装的工具，按工具接入或更换 Key。Claude Code、Codex CLI 和 Gemini CLI 可以保留原有模型设置，也可以指定模型。 |
| 指令、MCP 与技能 | 在一处保存常用指令、MCP 服务和技能，再选择哪些工具使用它们。 |
| 本机会话 | 搜索 Claude Code、Codex 和 Gemini CLI 留在本机的对话，导出 Markdown，或在终端继续会话。会话内容仅在本机读取。 |
| 本机用量 | 按工具、模型或项目汇总会话记录中的 Token 用量，查看输入、输出和缓存明细。 |

**托盘里的用量来自 dlazy 账号。** 在 macOS 和 Windows 上，将鼠标移到托盘图标，即可查看当前团队余额、你最近 24 小时的请求数、花费和 Token 数，以及已接入的工具。关闭主窗口后应用会留在托盘，点击图标可重新打开，悬停面板右上角可以退出。Linux 使用托盘菜单里的「打开 dlazy」和「退出」。

## 下载与安装

官网下载页会识别当前系统，也可以从下表直接获取最新正式版。[打开下载页](https://dlazy.com/zh/desktop)

| 平台 | 安装包 | 安装与更新 |
| --- | --- | --- |
| macOS（Apple 芯片 / Intel 通用） | [DMG](https://dlazy.com/api/desktop/download/mac) | 打开磁盘映像，把 dlazy 拖进「应用程序」后再启动，以便自动更新。 |
| Windows 10 / 11（64 位） | [EXE](https://dlazy.com/api/desktop/download/windows) · [MSI](https://dlazy.com/api/desktop/download/windows-msi) | 推荐 EXE，支持静默更新。统一部署可选 MSI，更新时系统会请求权限。 |
| Linux（x86_64 桌面环境） | [AppImage](https://dlazy.com/api/desktop/download/linux-appimage) · [DEB](https://dlazy.com/api/desktop/download/linux-deb) | 给 AppImage 添加执行权限后即可运行并自动更新。Debian / Ubuntu 也可安装 DEB，升级时重新下载安装包。 |

自动更新默认开启。桌面版在启动 10 秒后检查新版本，之后每 30 分钟检查一次。安装包在后台下载并校验大小和 SHA-256，主窗口收进托盘后才安装并重启。若某一版本自动安装失败，可在「设置」里手动重试。这里也可以关闭自动更新，或选择跟随系统，以及与 Web 端相同的 10 种界面语言。

## 首次接入

1. 打开桌面版，点击「在浏览器登录」，在浏览器里完成授权后回到应用。
2. 找到要接入的本机工具并点击「接入」。
3. 选择团队和你自己创建的可用 API Key。还没有 Key 时，点击「去网页创建」，创建后回到桌面版刷新列表。
4. 选择模型设置，点击「确认接入」，然后重新启动工具。部分工具需要在自己的模型菜单里选择 dlazy。Antigravity CLI 请从桌面版点击「启动」，以加载接入配置。

## 密钥与配置恢复

- **更换密钥**　在已接入的工具上点击「更换」。如果更换失败，工具仍使用原来的接入配置。
- **恢复原配置**　点击「恢复」可移除桌面版写入的密钥。如果接入后配置文件又被修改过，桌面版会先请你确认。
- **共用配置**　ChatGPT Desktop 与 Codex CLI 共用 `~/.codex`。接入或恢复其中一个，会同时影响另一个。
- **退出账号**　已经接入的工具会继续使用写入的 Key。要停止使用，请逐个点击「恢复」，退出账号后也可以操作。

---

## 开发者

### 本地运行与验证

准备 Node.js 22.13 或更高版本、pnpm 11.8.0、Rust 工具链及当前平台的 Tauri 构建依赖。在桌面版仓库根目录执行以下命令。

```sh
pnpm install --frozen-lockfile
pnpm dev
```

| 命令 | 用途 |
| --- | --- |
| `pnpm typecheck` | 检查前端 TypeScript 类型 |
| `cargo test --locked --manifest-path src-tauri/Cargo.toml` | 运行 Rust 测试，验证工具配置写入与恢复等行为 |
| `pnpm build` | 构建当前平台的安装包 |

桌面版默认连接 dlazy.com。本地联调时，先启动 Web 和后端，再运行 `DLAZY_DESKTOP_ORIGIN=http://localhost:5180 pnpm dev`。生产部署需要网页登录授权页和后端接口，后端启动时会应用数据库迁移。

<details>
<summary>语言、托盘与更新接口</summary>

- 语言和更新偏好保存在应用数据目录的 `settings.json`。组件使用 `t("中文", "English")`，新增面向用户的 Rust 消息时，在 `src/i18n.ts` 补上英文翻译，并同步更新 `src/messages/` 下的语言词典。
- 托盘面板从 `GET /api/desktop/summary` 获取账号用量摘要。
- `GET /api/desktop/release` 返回最新正式版各安装包的地址、大小和 SHA-256。后端用 `DESKTOP_RELEASE_REPO` 和可选的 `DESKTOP_RELEASE_GITHUB_TOKEN` 访问发布仓库。
- `GET /api/desktop/download/{platform}` 指向该平台的最新安装包，`GET /api/desktop/download/{tag}/{name}` 可中转指定版本的文件。

</details>

### 发布安装包

1. 在 `main` 上同步并提交 `package.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml` 和 `src-tauri/Cargo.lock` 中的应用版本。
2. 在发布机登录 GitHub CLI，使用可触发 Asale Actions 并上传 dlazy Release 的账号。运行 `pnpm release`，脚本会校验版本并推送 `main` 和 `vX.Y.Z` 标签。
3. 脚本会等待两边构建完成，将安装包收集到 dlazy 的发布草稿。本仓库的 `Desktop installers` 工作流构建 Linux 安装包。`asale-ai/asale` 的 `Sign dlazy installers` 工作流从指定标签和提交构建 Windows 和 macOS 安装包。Windows 使用 Azure Artifact Signing，macOS 使用 Developer ID 签名、完成 Apple 公证并验证 Gatekeeper。
4. 实机验证后发布正式 Release，已安装的桌面版才会收到更新。草稿和预发布版均不参与更新检查。

标签已推送但流程中断时，运行 `bash scripts/finish-release.sh vX.Y.Z` 继续。要复用已成功的 Asale 签名运行，可运行 `bash scripts/finish-release.sh vX.Y.Z ASALE_RUN_ID`。两个命令都只更新草稿。

在首次签名之前，在 `asale-ai/asale` 的 GitHub Actions 设置中配置以下项目。dlazy Windows 和 Asale Client 共用这些配置。

| GitHub 配置 | 名称 |
| --- | --- |
| Secrets | `AZURE_CLIENT_ID`、`AZURE_CLIENT_SECRET`、`AZURE_TENANT_ID` |
| Variables | `AZURE_ARTIFACT_SIGNING_ENDPOINT`、`AZURE_ARTIFACT_SIGNING_ACCOUNT`、`AZURE_ARTIFACT_SIGNING_CERTIFICATE_PROFILE` |

Azure 应用的服务主体需在对应的公开信任证书配置文件上拥有 Artifact Signing Certificate Profile Signer 角色。CI 会在签名配置缺失、任一安装包签名无效或缺少时间戳时停止。安装依赖后，可在本地 Windows 上运行 `pwsh scripts/package-windows.ps1 -NoSign` 试打包。
