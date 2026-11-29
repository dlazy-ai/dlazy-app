# dlazy 桌面版

在桌面版仓库根目录执行 `pnpm install --frozen-lockfile` 后，可以运行以下命令。

- `pnpm dev` 启动 Tauri 开发窗口。
- `pnpm build` 生成当前平台的安装包。
- `cargo test --locked --manifest-path src-tauri/Cargo.toml` 检查工具配置和恢复。

需要 Rust 工具链及 Tauri 对应平台的构建依赖。桌面版默认连接 dlazy.com。本地联调时同时启动 Web 和后端，执行 `DLAZY_DESKTOP_ORIGIN=http://localhost:5180 pnpm dev`。生产环境需要部署网页登录授权页和后端接口，后端启动时应用数据库迁移。

登录在浏览器里完成，桌面版会记住登录状态。在「AI 工具」里点击工具的「接入」，选择团队和自己创建的可用 API Key 后确认；已接入的工具可以「更换」密钥或「恢复」原来的配置。Claude Code、Codex 和 Gemini CLI 默认保留模型设置，也可以在接入时指定模型。需要自定义目录的工具会写入可用模型，部分工具需要在自己的模型菜单中选择 dlazy。ChatGPT Desktop 和 Codex CLI 共用 `~/.codex` 里的配置，接入和恢复对两者同时生效。Antigravity CLI 通过桌面版的「启动」按钮加载 dlazy 配置。

如果工具在接入后修改过配置，桌面版会在恢复前要求确认。更换密钥失败时，工具保持原来的接入。退出桌面账号后，已经接入的工具不受影响，仍可通过「恢复」移除密钥。

关闭窗口后，桌面版留在系统托盘里。鼠标移到托盘图标上会出现一个小面板，显示当前团队的余额、自己最近 24 小时的请求数、花费和 Token 数，以及已接入的工具；面板右上角的两个按钮分别打开主窗口和退出桌面版。点击托盘图标也会打开主窗口。Linux 的托盘不报告鼠标位置，那里用托盘菜单里的「打开 dlazy」和「退出」。再次启动桌面版会回到已经在运行的窗口。面板里的用量来自后端的 `/api/desktop/summary`。

## 设置与语言

主窗口顶部的「设置」页可以切换界面语言（跟随系统、简体中文、English）并开关自动更新。设置保存在应用数据目录的 `settings.json` 里；语言对主窗口、托盘面板和托盘菜单同时生效。界面文案写在组件里的 `t("中文", "English")`，Rust 侧返回的中文消息由 `src/i18n.ts` 的词典翻译，新增面向用户的 Rust 消息时要在那里补上对应的英文。

## 自动更新

桌面版启动 10 秒后以及之后每 30 分钟，向后端的 `GET /api/desktop/release` 查询最新版本。这个接口读取 `dlazy-ai/dlazy-app` 最新的正式 GitHub Release，返回各平台安装包的地址、大小和 SHA-256；安装包通过 `GET /api/desktop/download/{tag}/{name}` 由后端中转，`GET /api/desktop/download/{platform}` 则跳转到当前平台的最新安装包，下载页用的是它。后端用 `DESKTOP_RELEASE_REPO` 和 `DESKTOP_RELEASE_GITHUB_TOKEN` 配置仓库与可选的访问令牌。

开启自动更新时，新版本在后台下载，校验大小和 SHA-256 后暂存；安装只在主窗口关到托盘后进行，完成后在后台重新启动。关闭自动更新时，只在「设置」里提示有新版本，由用户点击「下载并安装」。某个版本安装失败一次后，不再自动重试这个版本，仍可手动再试。

各平台的安装方式如下。

- macOS：挂载 DMG，替换 `/Applications` 里的应用。直接从磁盘映像运行的副本不能自行更新。
- Windows：NSIS 安装包静默安装；MSI 安装时系统会弹出权限确认。
- Linux：AppImage 原地替换自身；DEB 不能自行更新，「设置」里会引导到下载页。

只有已发布的正式 Release 会被当作新版本，草稿和预发布不会。所以发布前可以先在草稿上实机验证，发布后已安装的桌面版才会收到更新。

## 发布安装包

在 `main` 上更新并提交 `package.json`、`src-tauri/tauri.conf.json` 和 `src-tauri/Cargo.toml` 的版本，同时更新 `src-tauri/Cargo.lock` 中的 `dlazy-desktop` 版本。然后运行 `pnpm release`，脚本会校验版本并将 `main` 和当前版本的 `vX.Y.Z` 标签一起推送。

发布机需要登录 GitHub CLI，账号须能触发 Asale 的 Actions 并上传 dlazy 的 Release。`pnpm release` 会等待两边构建完成，将 macOS 通用 DMG、Windows NSIS 和 MSI、Linux DEB 和 AppImage 一次收集到 dlazy 的发布草稿。实机验证后在 Releases 页面发布。

macOS 安装包由 `asale-ai/asale` 的 `Sign dlazy macOS` 工作流从指定的 dlazy 标签和提交构建。Asale 使用已有的 Developer ID 和 Apple 公证凭据，对应用、DMG 分别签名、公证、装订票据并验证 Gatekeeper。Windows 和 Linux 继续在本仓库的 `Desktop installers` 工作流构建。

标签推送后若中断，可运行 `bash scripts/finish-release.sh vX.Y.Z` 继续。已有成功的 Asale 运行可用 `bash scripts/finish-release.sh vX.Y.Z ASALE_RUN_ID` 取回指定产物。脚本只更新草稿。
