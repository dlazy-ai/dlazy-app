# dlazy 桌面版

在桌面版仓库根目录执行 `pnpm install --frozen-lockfile` 后，可以运行以下命令。

- `pnpm dev` 启动 Tauri 开发窗口。
- `pnpm build` 生成当前平台的安装包。
- `cargo test --locked --manifest-path src-tauri/Cargo.toml` 检查工具配置和恢复。

需要 Rust 工具链及 Tauri 对应平台的构建依赖。桌面版默认连接 dlazy.com。本地联调时同时启动 Web 和后端，执行 `DLAZY_DESKTOP_ORIGIN=http://localhost:5180 pnpm dev`。生产环境需要部署网页登录授权页和后端接口，后端启动时应用数据库迁移。

登录在浏览器里完成，桌面版会记住登录状态。在「AI 工具」里点击工具的「接入」，选择团队和自己创建的可用 API Key 后确认；已接入的工具可以「更换」密钥或「恢复」原来的配置。Claude Code、Codex 和 Gemini CLI 默认保留模型设置，也可以在接入时指定模型。需要自定义目录的工具会写入可用模型，部分工具需要在自己的模型菜单中选择 dlazy。ChatGPT Desktop 和 Codex CLI 共用 `~/.codex` 里的配置，接入和恢复对两者同时生效。Antigravity CLI 通过桌面版的「启动」按钮加载 dlazy 配置。

如果工具在接入后修改过配置，桌面版会在恢复前要求确认。更换密钥失败时，工具保持原来的接入。退出桌面账号后，已经接入的工具不受影响，仍可通过「恢复」移除密钥。

关闭窗口后，桌面版留在系统托盘里。鼠标移到托盘图标上会出现一个小面板，显示当前团队的余额、自己最近 24 小时的请求数、花费和 Token 数，以及已接入的工具；面板右上角的两个按钮分别打开主窗口和退出桌面版。点击托盘图标也会打开主窗口。Linux 的托盘不报告鼠标位置，那里用托盘菜单里的「打开 dlazy」和「退出」。再次启动桌面版会回到已经在运行的窗口。面板里的用量来自后端的 `/api/desktop/summary`。

## 发布安装包

在 `main` 上更新并提交 `package.json`、`src-tauri/tauri.conf.json` 和 `src-tauri/Cargo.toml` 的版本，同时更新 `src-tauri/Cargo.lock` 中的 `dlazy-desktop` 版本。然后运行 `pnpm release`，脚本会校验版本并将 `main` 和当前版本的 `vX.Y.Z` 标签一起推送。

标签会触发 GitHub Actions。macOS 产出支持 Apple Silicon 和 Intel 的通用 DMG，Windows x64 产出 NSIS EXE 和 MSI，Linux x64 产出 DEB 和 AppImage。三端通过后，安装包会附到 GitHub Release 草稿，实机验证后可以在 Releases 页面发布。也可以在 Actions 页面手动运行 Desktop installers，仅生成构建产物。

当前流程未配置 macOS Developer ID 签名与公证或 Windows 代码签名。分发前请在目标平台测试安装和启动。
