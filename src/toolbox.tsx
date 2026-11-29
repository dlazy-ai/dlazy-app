import { ArrowUpRight, Play, RefreshCw } from "lucide-react";
import { useEffect, useState } from "react";
import { rpc, type Installed, type Tool } from "./api";
import { ToolIcon } from "./brand";
import { recipe } from "./catalog";
import { useT } from "./i18n";
import { CARD, Command, Empty, Figures, Loading, PageHead, ROW, SearchBox, useCopy, type Host } from "./kit";
import { Button, Chip, cx } from "./ui";

type Props = {
  /** Missing while the computer is still being searched. */
  tools?: Tool[];
  /** Looks for tools again. */
  refresh: () => Promise<void>;
  /** Opens a tool's official page in the browser. */
  page: (id: string) => void;
  launch: (tool: Tool) => void;
  /** The action the window is busy with, e.g. `launch:claude`. */
  busy: string;
  host: Host;
};

/** What is installed on this computer and at which version, and how to install the rest. */
export function Toolbox({ tools, refresh, page, launch, busy, host }: Props) {
  const t = useT();
  const [versions, setVersions] = useState<Installed[]>();
  const [checking, setChecking] = useState(false);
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

  const needle = search.trim().toLowerCase();
  const shown = (tools ?? []).filter((tool) => `${tool.name} ${tool.vendor} ${tool.id}`.toLowerCase().includes(needle));
  const installed = shown.filter((tool) => tool.installed);
  const missing = shown.filter((tool) => !tool.installed);
  const found = (id: string) => versions?.find((row) => row.id === id);

  return (
    <>
      <PageHead eyebrow="Tools" title={t("本机工具", "Tools on this")} accent={t("管理", "computer")} text={t("查看本机装了哪些 AI 编程工具、各是什么版本；还没装的，照着官方命令一条就能装上。", "See which AI coding tools are on this computer and at which version. For the rest, one official command installs each.")}>
        <Figures
          rows={[
            [t("已安装", "Installed"), tools ? tools.filter((tool) => tool.installed).length : "–"],
            [t("可安装", "Available"), tools ? tools.filter((tool) => !tool.installed).length : "–"],
          ]}
        />
      </PageHead>

      <div className="mb-3 flex items-center justify-between gap-3">
        <SearchBox wide label={t("搜索工具", "Search tools")} value={search} onChange={setSearch} />
        <Button icon={<RefreshCw aria-hidden="true" />} loading={checking} disabled={!!busy} onClick={() => void check(true)}>
          {t("重新检测", "Check again")}
        </Button>
      </div>

      {!tools ? (
        <Loading label={t("正在检测本机工具", "Looking for tools on this computer")} />
      ) : !shown.length ? (
        <Empty>{needle ? t(`没有找到“${search.trim()}”。`, `Nothing found for "${search.trim()}".`) : t("没有可用的工具。", "No tools available.")}</Empty>
      ) : (
        <>
          {installed.length > 0 && (
            <section className="mb-6 animate-fade-up">
              <h2 className="label mb-2 px-1">
                {t("已安装", "Installed")} · {installed.length}
              </h2>
              <ul className={CARD}>
                {installed.map((tool) => {
                  const row = found(tool.id);
                  return (
                    <li key={tool.id} className={cx(ROW, "transition-colors hover:bg-black/[0.02]")}>
                      <ToolIcon tool={tool} />
                      <div className="min-w-0 flex-1">
                        <div className="flex items-center gap-2">
                          <h3 className="truncate font-display text-[15px] font-semibold">{tool.name}</h3>
                          {tool.desktop ? <Chip>{t("桌面应用", "Desktop app")}</Chip> : row?.version ? <Chip tone="success">v{row.version.replace(/^v/i, "")}</Chip> : versions ? <Chip>{t("版本未知", "Version unknown")}</Chip> : <Chip>{t("正在读取版本…", "Reading version…")}</Chip>}
                          {tool.applied && !tool.applied.conflict && <Chip tone="brand">{t("已接入", "Connected")}</Chip>}
                        </div>
                        <p className={cx("mt-0.5 truncate text-xs text-ash-500", row?.path && "selectable font-mono")} title={row?.path}>
                          {row?.path || t.displayName(tool.vendor)}
                        </p>
                      </div>
                      <div className="flex shrink-0 items-center gap-1.5">
                        <Button variant="ghost" icon={<ArrowUpRight aria-hidden="true" />} disabled={!!busy} onClick={() => page(tool.id)}>
                          {t("官方页面", "Official page")}
                        </Button>
                        <Button icon={<Play aria-hidden="true" />} loading={busy === `launch:${tool.id}`} disabled={!!busy} onClick={() => launch(tool)}>
                          {t("启动", "Launch")}
                        </Button>
                      </div>
                    </li>
                  );
                })}
              </ul>
            </section>
          )}

          {missing.length > 0 && (
            <section className="mb-6 animate-fade-up">
              <h2 className="label mb-2 px-1">
                {t("安装其他工具", "Install other tools")} · {missing.length}
              </h2>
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
                        <Button variant={how ? "ghost" : "secondary"} icon={<ArrowUpRight aria-hidden="true" />} disabled={!!busy} onClick={() => page(tool.id)}>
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
