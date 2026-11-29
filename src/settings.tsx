import { ArrowUpRight, BookOpen, Download, RefreshCw } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { saveSettings, usePreferences, useT, type Language, type Settings as Saved } from "./i18n";
import { Button, Select, Switch, cx } from "./ui";
import { checkUpdate, installUpdate, useUpdate } from "./updates";

const CARD = "rounded-2xl border border-line-light bg-white";
const megabytes = (bytes: number) => `${(bytes / 1048576).toFixed(bytes < 10485760 ? 1 : 0)} MB`;

function Row({ title, text, children }: { title: string; text?: ReactNode; children?: ReactNode }) {
  return (
    <div className="flex items-center gap-6 border-b border-line-light px-5 py-4 last:border-b-0">
      <div className="min-w-0 flex-1">
        <h3 className="text-sm font-medium">{title}</h3>
        {text && <p className="mt-0.5 text-[13px] leading-5 text-ash-600">{text}</p>}
      </div>
      <div className="flex shrink-0 items-center gap-2">{children}</div>
    </div>
  );
}

/** Language, updates and where to read more. */
export function Settings({ page, report }: { page: (id: string) => void; report: (error: unknown) => void }) {
  const t = useT();
  const { settings, version } = usePreferences();
  const update = useUpdate();
  const [saving, setSaving] = useState(false);
  const status = update.status;
  const latest = status?.latest;

  // The app looks on its own every half hour; opening this page asks right away.
  useEffect(() => void checkUpdate(true), []);

  async function save(next: Saved) {
    setSaving(true);
    try {
      await saveSettings(next);
    } catch (error) {
      report(error);
    } finally {
      setSaving(false);
    }
  }

  const percent = update.total ? Math.min(100, Math.floor((update.received / update.total) * 100)) : 0;
  const arriving = update.received > 0 && update.received < update.total;
  const swapping = update.install === "installing" || (update.install === "downloading" && update.total > 0 && update.received >= update.total);
  const working = update.install !== "idle";

  const state: ReactNode = swapping
    ? t("正在安装，完成后 dlazy 会自动重新打开…", "Installing. dlazy reopens by itself when it is done…")
    : update.install === "downloading"
      ? t(`正在下载 v${latest ?? ""}… ${percent}%`, `Downloading v${latest ?? ""}… ${percent}%`)
      : update.phase === "checking"
        ? t("正在检查…", "Checking…")
        : latest
          ? !status.installable
            ? t(`发现新版本 v${latest}。这份安装无法自行更新，请到下载页获取。`, `Version ${latest} is out. This copy cannot update itself, so get it from the download page.`)
            : status.ready
              ? t(`新版本 v${latest} 已下载完成，重新启动后生效。`, `Version ${latest} is downloaded. It takes effect after a restart.`)
              : arriving
                ? t(`正在后台下载 v${latest}… ${percent}%`, `Downloading v${latest} in the background… ${percent}%`)
                : t(`发现新版本 v${latest}（${megabytes(status.size)}）。`, `Version ${latest} is out (${megabytes(status.size)}).`)
          : update.phase === "none"
            ? t("已是最新版本。", "You have the latest version.")
            : null;

  return (
    <div className="animate-fade-up">
      <div className="mb-8">
        <p className="eyebrow">Settings</p>
        <h1 className="mt-3 font-display text-[34px] font-bold leading-[1.1] tracking-tight">
          {t("系统", "App")} <span className="font-pixel font-normal tracking-normal text-primary">{t("设置", "settings")}</span>
        </h1>
        <p className="mt-3 max-w-xl text-[15px] leading-6 text-ash-600">{t("选择界面语言，决定 dlazy 怎样保持最新。", "Choose the language of the app and how dlazy keeps itself up to date.")}</p>
      </div>

      <section className="mb-6">
        <h2 className="label mb-2 px-1">{t("通用", "General")}</h2>
        <div className={CARD}>
          <Row title={t("语言", "Language")} text={t("窗口、托盘面板和托盘菜单使用的语言。", "Used by the window, the tray panel and the tray menu.")}>
            <div className="w-44">
              <Select
                end
                label={t("语言", "Language")}
                value={settings.language}
                disabled={saving}
                options={[
                  { value: "system", label: t("跟随系统", "Same as the system") },
                  { value: "zh", label: "简体中文" },
                  { value: "en", label: "English" },
                ]}
                onChange={(language) => void save({ ...settings, language: language as Language })}
              />
            </div>
          </Row>
        </div>
      </section>

      <section className="mb-6">
        <h2 className="label mb-2 px-1">{t("软件更新", "Updates")}</h2>
        <div className={CARD}>
          <Row
            title={t(`当前版本 v${version || status?.current || "–"}`, `Version ${version || status?.current || "–"}`)}
            text={
              <>
                {state}
                {update.phase === "error" && update.error && (
                  <span role="alert" className="selectable block text-destructive">
                    {t.say(update.error)}
                  </span>
                )}
                {!working && latest && status.paused && (
                  <span className="selectable block text-[#8a5a0a]">
                    {t("上一次更新到这个版本没有完成，所以不再自动安装。可以手动再试一次。", "The last update to this version did not finish, so it is no longer installed automatically. You can try again by hand.")}
                    {status.reason && ` (${t.say(status.reason)})`}
                  </span>
                )}
              </>
            }
          >
            {!working && (
              <Button variant={latest ? "ghost" : "secondary"} icon={<RefreshCw aria-hidden="true" />} loading={update.phase === "checking"} onClick={() => void checkUpdate()}>
                {t("检查更新", "Check for updates")}
              </Button>
            )}
            {latest &&
              (status.installable ? (
                <Button variant="primary" icon={<Download aria-hidden="true" />} loading={working} onClick={() => void installUpdate()}>
                  {working ? t("正在更新…", "Updating…") : status.ready ? t("重启并更新", "Restart and update") : t("下载并安装", "Download and install")}
                </Button>
              ) : (
                <Button variant="primary" icon={<ArrowUpRight aria-hidden="true" />} onClick={() => page("download")}>
                  {t("前往下载页", "Open the download page")}
                </Button>
              ))}
          </Row>
          {(update.install === "downloading" || (!working && arriving)) && (
            <div className="border-b border-line-light px-5 py-3" role="progressbar" aria-label={t("下载进度", "Download progress")} aria-valuemin={0} aria-valuemax={100} aria-valuenow={percent}>
              <div className="h-1.5 overflow-hidden rounded-full bg-ash-300">
                <div className={cx("h-full rounded-full bg-primary transition-[width] duration-200", swapping && "animate-pulse")} style={{ width: `${percent}%` }} />
              </div>
            </div>
          )}
          <Row
            title={t("自动更新", "Update automatically")}
            text={t("有新版本时在后台下载，等窗口关到托盘后自动安装，不打断你手上的事。", "Downloads new versions in the background and installs them once the window is closed to the tray, so it never interrupts you.")}
          >
            <Switch label={t("自动更新", "Update automatically")} checked={settings.auto_update} disabled={saving} onChange={(auto_update) => void save({ ...settings, auto_update })} />
          </Row>
        </div>
      </section>

      <section>
        <h2 className="label mb-2 px-1">{t("帮助", "Help")}</h2>
        <div className={CARD}>
          <Row title={t("使用文档", "Documentation")} text={t("怎样登录、接入和恢复 AI 工具，以及常见问题。", "How to sign in, connect and restore AI tools, plus common questions.")}>
            <Button icon={<BookOpen aria-hidden="true" />} onClick={() => page("docs")}>
              {t("打开文档", "Open the docs")}
            </Button>
          </Row>
          <Row title={t("下载页", "Download page")} text={t("各个系统的安装包，以及手动安装的方法。", "Installers for every system, and how to install by hand.")}>
            <Button icon={<ArrowUpRight aria-hidden="true" />} onClick={() => page("download")}>
              {t("打开下载页", "Open the download page")}
            </Button>
          </Row>
        </div>
      </section>
    </div>
  );
}
