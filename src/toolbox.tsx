import { ArrowUpRight, Check, Download, Play, RefreshCw, RotateCcw, Zap } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { rpc, type Installed, type Tool } from "./api";
import { ToolIcon } from "./brand";
import { recipe } from "./catalog";
import { useT } from "./i18n";
import { CARD, Command, Empty, Figures, Loading, PageHead, ROW, SearchBox, useCopy, type Host } from "./kit";
import { Button, Chip, IconButton, Segmented, cx } from "./ui";

export type Action = "launch" | "restart" | "download" | "apply" | "restore";

/** Whether the tool is connected to dLazy, shown the same on every page. */
export function ConnectionChips({ tool }: { tool: Tool }) {
  const t = useT();
  const applied = tool.applied;
  if (tool.config_error)
    return (
      <Chip tone="danger" title={t.say(tool.config_error)}>
        {t("恢复记录异常", "Restore record unreadable")}
      </Chip>
    );
  if (applied?.conflict)
    return (
      <Chip tone="warning" title={t("dLazy 写入的接入设置已被别的程序改掉或移除，工具现在不走 dLazy。", "Another program changed or removed the settings dLazy wrote, so the tool no longer goes through dLazy.")}>
        {t("配置已被外部修改", "Changed elsewhere")}
      </Chip>
    );
  if (applied)
    return (
      <Chip tone="success">
        <Check aria-hidden="true" />
        {t("已接入", "Connected")}
      </Chip>
    );
  return tool.installed && tool.protocol ? <Chip>{t("未接入", "Not connected")}</Chip> : null;
}

/** Connect, change or restore, shown the same on every page. */
export function ConnectionButtons({ tool, busy, act }: { tool: Tool; busy: string; act: (action: Action) => void }) {
  const t = useT();
  const applied = tool.applied;
  if (applied)
    return (
      <>
        {tool.installed && !applied.conflict && (
          <Button variant="ghost" disabled={!!busy} onClick={() => act("apply")}>
            {t("更换", "Change")}
          </Button>
        )}
        <Button icon={<RotateCcw aria-hidden="true" />} loading={busy === `restore:${tool.id}`} disabled={!!busy} onClick={() => act("restore")}>
          {t("恢复", "Restore")}
        </Button>
      </>
    );
  if (!tool.installed || !tool.protocol) return null;
  return (
    <Button variant="primary" className="min-w-16" disabled={!!busy || !!tool.config_error} onClick={() => act("apply")}>
      {t("接入", "Connect")}
    </Button>
  );
}

type Filter = "all" | "installed" | "applied";

type Props = {
  /** Missing while the computer is still being searched. */
  tools?: Tool[];
  /** Looking for tools has taken longer than expected. */
  slow: boolean;
  /** Looks for tools again. */
  refresh: () => Promise<void>;
  /** Opens a tool's official page in the browser. */
  page: (id: string) => void;
  act: (tool: Tool, action: Action) => void;
  /** Opens the dialog that writes one key into several tools at once. */
  bind: () => void;
  /** How many tools the one-go dialog could write into. */
  ready: number;
  /** The tool is running with the configuration from before a change. */
  stale: (tool: Tool) => boolean;
  /** The action the window is busy with, e.g. `launch:claude`. */
  busy: string;
  host: Host;
  /** Shown above the list, e.g. the sign-in prompt. */
  children?: ReactNode;
};

/** Starts the tool, or restarts it when the running copy still has the configuration from before a change. */
export function LaunchButton({ tool, stale, busy, act, variant = "ghost" }: { tool: Tool; stale: boolean; busy: string; act: (action: "launch" | "restart") => void; variant?: "ghost" | "secondary" }) {
  const t = useT();
  return stale ? (
    <Button
      variant={variant}
      icon={<RefreshCw aria-hidden="true" />}
      loading={busy === `restart:${tool.id}`}
      disabled={!!busy}
      title={t.format("{0} 正在运行，还在用修改前的配置。重启后生效。", "{0} is running with the configuration from before the change. Restart it for the change to take effect.", tool.name)}
      onClick={() => act("restart")}
    >
      {t("重启", "Restart")}
    </Button>
  ) : (
    <Button variant={variant} icon={<Play aria-hidden="true" />} loading={busy === `launch:${tool.id}`} disabled={!!busy} onClick={() => act("launch")}>
      {t("启动", "Launch")}
    </Button>
  );
}

/** Every tool dLazy knows: what is installed and at which version, whether it goes through dLazy, and how to install the rest. */
export function Toolbox({ tools, slow, refresh, page, act, bind, ready, stale, busy, host, children }: Props) {
  const t = useT();
  const [versions, setVersions] = useState<Installed[]>();
  const [checking, setChecking] = useState(false);
  const [filter, setFilter] = useState<Filter>("all");
  const [search, setSearch] = useState("");
  const [copied, copy] = useCopy();

  async function check(again: boolean) {
    setChecking(true);
    try {
      if (again) await refresh();
      setVersions(await rpc<Installed[]>("tool_versions", { refresh: again }));
    } catch (error) {
      setVersions((current) => current ?? []);
      host.report(error);
    } finally {
      setChecking(false);
    }
  }
  useEffect(() => void check(false), []);

  const all = tools ?? [];
  const peer = (tool: Tool) => all.find((other) => other.id === tool.shares || other.shares === tool.id);
  const found = (id: string) => versions?.find((row) => row.id === id);
  const needle = search.trim().toLowerCase();
  const shown = all.filter((tool) => (filter === "all" || (filter === "installed" && tool.installed) || (filter === "applied" && tool.applied)) && `${tool.name} ${tool.vendor} ${tool.id}`.toLowerCase().includes(needle));
  // Rows keep the catalog order: connecting or restoring a tool must not move its row,
  // or the next click lands on another tool. Only tools that are not installed go last.
  const installed = shown.filter((tool) => tool.installed);
  const missing = shown.filter((tool) => !tool.installed);
  const counts = { installed: all.filter((tool) => tool.installed).length, applied: all.filter((tool) => tool.applied).length };

  return (
    <>
      <PageHead eyebrow={t("工具", "Tools")} title={t("为 AI 工具接入 dlazy", "Connect your AI tools to dlazy")} text={t("选一把 API Key，一键写进本机的 AI 工具。不想用了，随时一键恢复原样。", "Pick an API key and write it into the AI tools on this computer in one click. One more click puts everything back.")}>
        <Figures
          rows={[
            [t("已安装", "Installed"), tools ? counts.installed : "–"],
            [t("已接入", "Connected"), tools ? counts.applied : "–"],
          ]}
        />
      </PageHead>

      {children}

      <div className="mb-3 flex items-center justify-between gap-3">
        <Segmented
          small
          label={t("筛选工具", "Filter tools")}
          value={filter}
          onChange={setFilter}
          options={[
            { value: "all", label: t("全部", "All"), count: all.length },
            { value: "installed", label: t("已安装", "Installed"), count: counts.installed },
            { value: "applied", label: t("已接入", "Connected"), count: counts.applied },
          ]}
        />
        <div className="flex items-center gap-1">
          <SearchBox label={t("搜索工具", "Search tools")} value={search} onChange={setSearch} />
          <IconButton label={t("重新检测本机工具", "Look for tools again")} loading={checking} disabled={!!busy || checking} onClick={() => void check(true)}>
            <RefreshCw aria-hidden="true" />
          </IconButton>
          <Button variant="primary" className="ml-1" icon={<Zap aria-hidden="true" />} disabled={!!busy || !ready} title={tools && !ready ? t("本机没有可以接入的工具", "No tool on this computer can be connected") : undefined} onClick={bind}>
            {t("一键绑定", "Connect in one go")}
          </Button>
        </div>
      </div>

      {!tools && slow ? (
        <div className={cx(CARD, "flex items-center justify-between gap-4 px-5 py-4")}>
          <p role="status" className="text-sm text-ash-600">{t("检测本机工具耗时较长，可以刷新重试。", "Looking for tools is taking longer than expected.")}</p>
          <Button icon={<RefreshCw aria-hidden="true" />} onClick={() => window.location.reload()}>
            {t("刷新重试", "Reload and retry")}
          </Button>
        </div>
      ) : !tools ? (
        <Loading label={t("正在检测本机工具", "Looking for tools on this computer")} rows={5} />
      ) : !shown.length ? (
        <Empty>
          {needle
            ? t.format("没有找到“{0}”。", "Nothing found for \"{0}\".", search.trim())
            : filter === "applied"
              ? t("还没有接入任何工具。", "No tools are connected yet.")
              : filter === "installed"
                ? t("没有检测到已安装的工具，可以在“全部”里下载安装。", "No installed tools were found. You can get them under All.")
                : t("没有可用的工具。", "No tools available.")}
        </Empty>
      ) : (
        <>
          {installed.length > 0 && (
            <section className="mb-6 animate-fade-up">
              {filter === "all" && (
                <h2 className="label mb-2 px-1">
                  {t("已安装", "Installed")} · {installed.length}
                </h2>
              )}
              <ul className={CARD}>
                {installed.map((tool) => {
                  const row = found(tool.id);
                  const applied = tool.applied;
                  const other = tool.shares && peer(tool);
                  const kind = tool.desktop ? t("桌面应用", "Desktop app") : t("命令行工具", "Command-line tool");
                  return (
                    <li key={tool.id} className={cx(ROW, "transition-colors hover:bg-black/[0.02]")}>
                      <ToolIcon tool={tool} />
                      <div className="min-w-0 flex-1">
                        <div className="flex items-center gap-2">
                          <h3 className="truncate font-display text-[15px] font-semibold">{tool.name}</h3>
                          {!tool.desktop && row?.version && <Chip>v{row.version.replace(/^v/i, "")}</Chip>}
                          <ConnectionChips tool={tool} />
                        </div>
                        <p className="mt-0.5 truncate text-[13px] text-ash-600" title={row?.path || undefined}>
                          {[...(applied ? [t.displayName(applied.team_name), applied.key_name, applied.model ?? t("默认模型", "Default model")] : [t.displayName(tool.vendor), kind]), other && t.format("与 {0} 共用配置", "Shares {0}'s configuration", other.name)].filter(Boolean).join(" · ")}
                        </p>
                      </div>
                      <div className="flex shrink-0 items-center gap-1.5">
                        <IconButton label={t("官方页面", "Official page")} disabled={!!busy} onClick={() => page(tool.id)}>
                          <ArrowUpRight aria-hidden="true" />
                        </IconButton>
                        <LaunchButton tool={tool} stale={stale(tool)} busy={busy} act={(action) => act(tool, action)} />
                        <ConnectionButtons tool={tool} busy={busy} act={(action) => act(tool, action)} />
                      </div>
                    </li>
                  );
                })}
              </ul>
            </section>
          )}

          {missing.length > 0 && (
            <section className="mb-6 animate-fade-up">
              {filter === "all" && (
                <h2 className="label mb-2 px-1">
                  {t("未安装", "Not installed")} · {missing.length}
                </h2>
              )}
              <ul className={CARD}>
                {missing.map((tool) => {
                  const how = recipe(tool.id);
                  return (
                    <li key={tool.id} className="border-b border-line-light px-5 py-3.5 last:border-b-0">
                      <div className="flex items-center gap-4">
                        <ToolIcon tool={tool} faded />
                        <div className="min-w-0 flex-1">
                          <h3 className="truncate font-display text-[15px] font-semibold text-ash-700">{tool.name}</h3>
                          <p className="mt-0.5 truncate text-[13px] text-ash-600">{[t.displayName(tool.vendor), how?.needs ? t(...how.needs) : !how && t("请前往官方页面下载安装", "Download the installer from the official page")].filter(Boolean).join(" · ")}</p>
                        </div>
                        <Button variant={how ? "ghost" : "secondary"} icon={how ? <ArrowUpRight aria-hidden="true" /> : <Download aria-hidden="true" />} disabled={!!busy} onClick={() => page(tool.id)}>
                          {how ? t("官方文档", "Official docs") : t("下载安装", "Get it")}
                        </Button>
                      </div>
                      {how && (
                        <div className="mt-2.5 pl-14">
                          <Command value={how.command} copied={copied === tool.id} copy={() => copy(tool.id, how.command)} />
                        </div>
                      )}
                    </li>
                  );
                })}
              </ul>
              <p className="mt-3 px-1 text-xs leading-5 text-ash-500">{t("命令来自各工具的官方文档，复制到终端里运行。装好后点“重新检测”。", "The commands come from each tool's own documentation. Run them in a terminal, then check again.")}</p>
            </section>
          )}
        </>
      )}
    </>
  );
}
