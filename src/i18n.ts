import { useMemo, useSyncExternalStore } from "react";
import { rpc } from "./api";
import { resolveLocale, type Language, type Locale } from "./locales";
import { translate } from "./translations";

export type Settings = { auto_update: boolean; language: Language };
type State = { settings: Settings; version: string; locale: Locale };

const resolve = (language: Language) => resolveLocale(language, navigator.languages?.length ? navigator.languages : [navigator.language]);
const updateDocumentLanguage = (locale: Locale) => { document.documentElement.lang = locale === "zh" ? "zh-CN" : locale; };

let state: State = { settings: { auto_update: true, language: "system" }, version: "", locale: resolve("system") };
const listeners = new Set<() => void>();

function apply(settings: Settings, version = state.version) {
  const locale = resolve(settings.language);
  // The OS menu handles explicit choices. The main webview resolves system preferences.
  if (settings.language === "system" && location.hash !== "#panel" && (locale !== state.locale || state.settings.language !== "system" || !state.version)) {
    void rpc("tray_language", { locale }).catch(() => {});
  }
  state = { settings, version, locale };
  updateDocumentLanguage(locale);
  listeners.forEach((listener) => listener());
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

// Sent to every window when the settings are saved in one of them.
let receivedSettingsEvent = false;
window.addEventListener("dlazy:settings", (event) => {
  receivedSettingsEvent = true;
  apply((event as CustomEvent<Settings>).detail);
});
window.addEventListener("languagechange", () => {
  if (state.settings.language === "system") apply(state.settings);
});
rpc<Settings & { version: string }>("get_settings")
  .then(({ version, ...settings }) => {
    apply(receivedSettingsEvent ? state.settings : settings, version);
  })
  .catch(() => {});
updateDocumentLanguage(state.locale);

/** The saved settings and the version of this copy of the app. */
export function usePreferences() {
  return useSyncExternalStore(subscribe, () => state);
}

/** Saves the settings. Every window, this one included, hears about it through `dlazy:settings`. */
export const saveSettings = (settings: Settings) => rpc("set_settings", { settings });

// ---- Messages that come from the app itself, which always speaks Chinese ----

const EXACT: Record<string, string> = {
  "API Key 格式不正确": "The API key is not in a valid format",
  "Antigravity 的 dlazy 启动配置已存在": "Antigravity already has a dlazy launch profile",
  "工具的启动设置不存在": "The tool’s launch settings were not found",
  "Antigravity 的启动设置不存在": "Antigravity's launch settings were not found",
  "Claude Desktop 中已存在 dlazy 配置": "Claude Desktop already has a dlazy configuration",
  "Claude Desktop 的直连模式仅支持 Claude 模型": "Claude Desktop's direct mode only works with Claude models",
  "Claude Desktop 的第三方配置目前适用于 macOS 和 Windows": "Third-party configuration for Claude Desktop is available on macOS and Windows",
  "Codex 不支持 SSE 类型的 MCP 服务": "Codex cannot use MCP servers of the SSE type",
  "Copilot 中已存在同名 dlazy 模型": "Copilot already has a dlazy model with this name",
  "DeepSeek Harness 配置含有不兼容的 YAML 结构，原文件已保留": "The DeepSeek Harness configuration uses YAML this app cannot edit. The file was left as it was",
  "Oh My Pi 的配置名称无效": "The Oh My Pi profile name is not valid",
  "TOML 格式无效，原配置已保留": "The TOML is not valid. The configuration was left as it was",
  "TOML 配置结构不兼容": "The TOML configuration has a layout this app cannot edit",
  "YAML 格式不兼容，原配置已保留": "The YAML cannot be edited by this app. The configuration was left as it was",
  "ZCode 的配置版本不兼容": "This version of the ZCode configuration is not supported",
  "dlazy 请求失败": "The request to dlazy failed",
  "下载中断，请检查网络后重试": "The download was interrupted. Check your network and try again",
  "原位置已有同名会话，无法恢复": "A session with this name is already in the original place, so it cannot be restored",
  "另一项工具配置操作正在进行，请稍后重试": "Another tool is being configured. Try again in a moment",
  "名称只能包含字母、数字、横线和下划线": "The name may only contain letters, digits, hyphens and underscores",
  "回收站里没有这个会话": "This session is not in the bin",
  "回收站里的记录已损坏，无法恢复": "The record in the bin is damaged and cannot be restored",
  "安装位置的路径无法识别": "The path dlazy is installed at cannot be read",
  "安装包与发布信息不一致，请稍后重试": "The installer does not match the release. Try again later",
  "安装包校验失败，请稍后重试": "The installer failed verification. Try again later",
  "安装包里没有应用程序": "The installer does not contain the app",
  "工具中已存在同名配置，应用已停止": "The tool already has a configuration with this name, so nothing was changed",
  "工具配置已在应用后被修改。请保留当前配置，或确认后恢复应用前的版本。": "The tool's configuration was changed after it was connected. Keep it, or confirm to restore the earlier version.",
  "已是最新版本": "You already have the latest version",
  "已有同名的 MCP 服务": "An MCP server with this name already exists",
  "当前团队已变更，请刷新后重试": "The current team has changed. Refresh and try again",
  "技能内容不能为空，也不能太长": "The skill must have content, and not too much of it",
  "技能名称只能包含字母、数字、点、横线和下划线": "The skill name may only contain letters, digits, dots, hyphens and underscores",
  "技能名称无效": "The skill name is not valid",
  "指令内容太长": "The instructions are too long",
  "指令文件不可安全编辑": "The instruction file cannot be edited safely",
  "操作未能完成，请重试": "That did not finish. Try again",
  "新配置未能完全撤回": "The new configuration could not be fully undone",
  "无效的 dlazy 网站地址": "The dlazy site address is not valid",
  "无法下载更新，请检查网络后重试": "Could not download the update. Check your network and try again",
  "无法从工具中移除技能": "Could not remove the skill from the tool",
  "无法保存 MCP 服务": "Could not save the MCP server",
  "无法保存安装包": "Could not save the installer",
  "无法保存技能": "Could not save the skill",
  "无法保存指令": "Could not save the instructions",
  "无法保存设置": "Could not save the settings",
  "无法写入下载文件夹": "Could not write to the Downloads folder",
  "无法写入指令文件": "Could not write the instruction file",
  "无法准备更新": "Could not prepare the update",
  "无法创建更新目录": "Could not create the folder for updates",
  "无法删除技能": "Could not delete the skill",
  "无法启动 dlazy": "Could not start dlazy",
  "无法启动安装程序": "Could not start the installer",
  "无法启动更新程序": "Could not start the updater",
  "无法启动此应用": "Could not start this app",
  "无法安装更新": "Could not install the update",
  "无法导入技能": "Could not import the skill",
  "无法恢复这个会话": "Could not restore this session",
  "无法打开下载文件夹": "Could not open the Downloads folder",
  "无法打开安装包": "Could not open the installer",
  "无法打开系统浏览器": "Could not open the browser",
  "无法打开终端": "Could not open a terminal",
  "无法找到用户目录": "Could not find your home folder",
  "无法把会话移到回收站": "Could not move the session to the bin",
  "无法把技能链接到工具": "Could not link the skill into the tool",
  "无法检测本机工具": "Could not look for tools on this computer",
  "无法检测正在运行的工具": "Could not detect running tools",
  "无法清空回收站": "Could not empty the bin",
  "无法识别登录状态": "Could not tell whether you are signed in",
  "无法识别的 MCP 服务类型": "This type of MCP server is not recognised",
  "无法识别的设置": "These settings are not recognised",
  "无法读取 API Key": "Could not read the API key",
  "无法读取已保存的 MCP 服务": "Could not read the saved MCP servers",
  "无法读取已保存的指令": "Could not read the saved instructions",
  "无法读取模型目录": "Could not read the model list",
  "无法读取版本信息": "Could not read the release information",
  "无法读取这个会话": "Could not read this session",
  "无法连接 dlazy，请检查网络后重试": "Could not reach dlazy. Check your network and try again",
  "暂不支持读取这个工具的会话": "Sessions of this tool cannot be read yet",
  "更换失败，已保留原来的接入": "The change failed. The earlier connection was kept",
  "未找到可用的终端应用": "No terminal app was found",
  "未找到该工具": "This tool was not found",
  "本地恢复记录无法读取": "The saved copy of the original configuration cannot be read",
  "此工具暂不支持写入配置": "This tool cannot be configured from here yet",
  "没有可用的下载地址": "No download address is available",
  "没有找到工具，请安装后重新检测": "The tool was not found. Install it and look again",
  "没有找到这个 MCP 服务，请刷新后重试": "This MCP server was not found. Refresh and try again",
  "没有找到这个会话，请刷新列表后重试": "This session was not found. Refresh the list and try again",
  "没有找到这个技能，请刷新后重试": "This skill was not found. Refresh and try again",
  "没有找到这条指令，请刷新后重试": "These instructions were not found. Refresh and try again",
  "登录响应缺少凭证": "The sign-in reply carried no credential",
  "登录已过期，请重新登录": "Your sign-in has expired. Sign in again",
  "登录请求已过期，请重新登录": "The sign-in request has expired. Sign in again",
  "缺少模型": "No model was given",
  "该 API Key 没有可配置的模型": "This API key has no models that can be configured",
  "该工具或 API Key 无法使用所选模型": "This tool or API key cannot use the chosen model",
  "请先启动一次 Oh My Pi，完成旧版模型配置迁移": "Start Oh My Pi once first, so it can migrate its old model configuration",
  "请先安装该工具并重新检测": "Install the tool first, then look again",
  "请先恢复当前配置，再应用新的 API Key": "Restore the current configuration before applying a new API key",
  "请先把 dlazy 拖到“应用程序”文件夹，再从那里打开": "Drag dlazy into the Applications folder first, then open it from there",
  "请先登录": "Sign in first",
  "请填写不超过 80 个字的名称": "Enter a name of at most 80 characters",
  "请填写以 http:// 或 https:// 开头的地址": "Enter an address that starts with http:// or https://",
  "请填写启动命令": "Enter the command that starts the server",
  "请填写技能说明": "Enter a description of the skill",
  "请填写指令内容": "Enter the instructions",
  "请选择该团队内由你创建、已启用且未过期的 API Key": "Choose an API key in this team that you created, is enabled and has not expired",
  "资源库里已有同名技能": "The library already has a skill with this name",
  "资源库里没有这个技能，请先导入": "The library does not have this skill. Import it first",
  "这个会话无法在终端继续": "This session cannot be continued in a terminal",
  "这个工具不支持 MCP 服务": "This tool does not support MCP servers",
  "这个工具不支持技能": "This tool does not support skills",
  "这个工具没有指令文件": "This tool has no instruction file",
  "这个工具里已有同名技能，请先导入资源库": "This tool already has a skill with this name. Import it into the library first",
  "这个技能不是由 dlazy 放进去的，未作改动": "dlazy did not put this skill there, so it was left alone",
  "这份安装无法自行更新，请从下载页下载新版本": "This copy cannot update itself. Get the new version from the download page",
  "配置不是可识别的 JSON，原配置已保留": "The configuration is not valid JSON. It was left as it was",
  "配置中的列表格式不兼容": "A list in the configuration has a layout this app cannot edit",
  "配置目录不存在": "The configuration folder does not exist",
  "配置结构与当前版本不兼容": "The configuration has a layout this version cannot edit",
};

const PATTERN: [RegExp, string][] = [
  [/^dlazy 返回了无法读取的响应（(.+)）$/, "dlazy sent a reply that could not be read ($1)"],
  [/^导入中断，技能已保存在 (.+)$/, "The import was interrupted. The skill is saved at $1"],
  [/^无法下载更新（(.+)）$/, "Could not download the update ($1)"],
  [/^无法保存 (.+)$/, "Could not save $1"],
  [/^无法更新 (.+)$/, "Could not update $1"],
  [/^无法读取 (.+)$/, "Could not read $1"],
  [/^更换失败，原来的接入也未能还原（(.+)）$/, "The change failed, and the earlier connection could not be put back ($1)"],
  [/^没有权限替换 (.+)，请从下载页下载新版本$/, "No permission to replace $1. Get the new version from the download page"],
  [/^已接入，但 dLazy MCP 未能写入：(.+)$/, "Connected, but the dLazy MCP server could not be added: $1"],
  [/^部分配置需要恢复：(.+)$/, "Part of the configuration still needs restoring: $1"],
  [/^配置中已存在 (.+)，请先在工具里移除或重命名该项$/, "The configuration already has $1. Remove or rename it in the tool first"],
  [/^配置中已存在 (.+)$/, "The configuration already has $1"],
  [/^配置刚被修改：(.+)$/, "The configuration was just changed: $1"],
  [/^配置已被其他程序修改：(.+)。请重试。$/, "Another program changed the configuration: $1. Try again."],
  [/^配置已被其他程序修改：(.+)$/, "Another program changed the configuration: $1"],
  [/^配置文件不可安全编辑：(.+)$/, "The configuration file cannot be edited safely: $1"],
];

function say(locale: Locale, message: string): string {
  if (locale === "zh") return message;
  const exact = Object.hasOwn(EXACT, message) ? EXACT[message] : undefined;
  if (exact) return translate(locale, message, exact);
  // Errors can include context from a local tool or filesystem. Keep the original detail.
  for (const [pattern, english] of PATTERN) {
    const match = pattern.exec(message);
    if (match) return translate(locale, message, english).replace("$1", () => say(locale, match[1]));
  }
  return message.includes(": ") ? message.split(": ").map((part) => say(locale, part)).join(": ") : message;
}

/** Company names the app spells in Chinese. */
const NAMES: Record<string, readonly [string, string]> = { 腾讯: ["腾讯", "Tencent"], 智谱: ["智谱", "Zhipu"], 团队: ["团队", "Team"] };

export type T = ((zh: string, en: string) => string) & {
  locale: Locale;
  format: (zh: string, en: string, ...values: (string | number)[]) => string;
  say: (message: string) => string;
  displayName: (name: string) => string;
};

function translator(locale: Locale): T {
  const t = (zh: string, en: string) => translate(locale, zh, en);
  return Object.assign(t, {
    locale,
    format: (zh: string, en: string, ...values: (string | number)[]) =>
      t(zh, en).replace(/\{(\d+)\}/g, (match, index) => values[index] === undefined ? match : String(values[index])),
    say: (message: string) => say(locale, message),
    displayName: (name: string) => Object.hasOwn(NAMES, name) ? t(...NAMES[name]) : name,
  });
}

/** Pick the text for the locale shared by the main window and the tray panel. */
export function useT(): T {
  const locale = useSyncExternalStore(subscribe, () => state.locale);
  return useMemo(() => translator(locale), [locale]);
}
