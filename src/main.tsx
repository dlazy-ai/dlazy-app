import { ArrowUpRight, ChartColumn, Check, Copy, Download, KeyRound, Library as Shelf, LogOut, MessagesSquare, Play, RefreshCw, RotateCcw, Settings as Cog, ShieldCheck, Wrench, Zap } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import { rpc, signedOut, usable, type Key, type Session, type Tool } from "./api";
import { ApplyDialog } from "./apply";
import { BindDialog, bindable } from "./bind";
import { Panel } from "./panel";
import { Logo, ToolIcon } from "./brand";
import { useT, type T } from "./i18n";
import { CARD, Loading, PageHead, Figures, ROW, SearchBox, type Host } from "./kit";
import { Library } from "./library";
import { Sessions } from "./sessions";
import { Settings } from "./settings";
import { LaunchButton, Toolbox } from "./toolbox";
import { useUpdate } from "./updates";
import { Usage } from "./usage";
import { Button, Chip, Dialog, IconButton, Menu, Segmented, Select, Toast, cx, type Notice } from "./ui";
import "./style.css";

type View = "bind" | "tools" | "chats" | "library" | "usage" | "keys" | "settings";
type Filter = "all" | "installed" | "applied";
type Open = { kind: "apply" | "restore"; id: string } | { kind: "bind" } | { kind: "secret"; name: string; value: string };

const role = (id: string, t: T) => ({ owner: t("所有者", "Owner"), admin: t("管理员", "Admin"), member: t("成员", "Member") })[id] ?? id;

type Action = "launch" | "restart" | "download" | "apply" | "restore";

function ToolRow({ tool, peer, stale, busy, act }: { tool: Tool; peer?: Tool; stale: boolean; busy: string; act: (action: Action) => void }) {
  const t = useT();
  const applied = tool.applied;
  const kind = tool.desktop ? t("桌面应用", "Desktop app") : t("命令行工具", "Command-line tool");
  return (
    <li className={cx(ROW, "transition-colors hover:bg-black/[0.02]")}>
      <ToolIcon tool={tool} faded={!tool.installed} />
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2">
          <h3 className={cx("truncate font-display text-[15px] font-semibold", !tool.installed && "text-ash-700")}>{tool.name}</h3>
          {applied && !applied.conflict && (
            <Chip tone="success">
              <Check aria-hidden="true" />
              {t("已接入", "Connected")}
            </Chip>
          )}
          {applied?.conflict && (
            <Chip tone="warning" title={t("接入后，这个工具的配置又被别的程序改过。", "Another program changed this tool's configuration after it was connected.")}>
              {t("配置已被外部修改", "Changed elsewhere")}
            </Chip>
          )}
          {tool.config_error && (
            <Chip tone="danger" title={t.say(tool.config_error)}>
              {t("恢复记录异常", "Restore record unreadable")}
            </Chip>
          )}
        </div>
        <p className="mt-0.5 truncate text-[13px] text-ash-600">
          {[...(applied ? [t.displayName(applied.team_name), applied.key_name, applied.model ?? t("默认模型", "Default model")] : [t.displayName(tool.vendor), kind]), tool.shares && peer && t.format("与 {0} 共用配置", "Shares {0}'s configuration", peer.name)].filter(Boolean).join(" · ")}
        </p>
      </div>
      <div className="flex shrink-0 items-center gap-1.5">
        {tool.installed ? (
          <LaunchButton tool={tool} stale={stale} busy={busy} act={act} />
        ) : (
          <Button icon={<Download aria-hidden="true" />} disabled={!!busy} onClick={() => act("download")}>
            {t("下载安装", "Get it")}
          </Button>
        )}
        {applied ? (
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
        ) : (
          tool.installed &&
          tool.protocol && (
            <Button variant="primary" className="min-w-16" disabled={!!busy || !!tool.config_error} onClick={() => act("apply")}>
              {t("接入", "Connect")}
            </Button>
          )
        )}
      </div>
    </li>
  );
}

function App() {
  const t = useT();
  const update = useUpdate();
  const [tools, setTools] = useState<Tool[]>();
  const [slowTools, setSlowTools] = useState(false);
  useEffect(() => {
    if (tools !== undefined) return;
    const timer = setTimeout(() => setSlowTools(true), 8000);
    return () => clearTimeout(timer);
  }, [tools]);
  const [session, setSession] = useState<Session>();
  const [orgId, setOrgId] = useState("");
  const [keys, setKeys] = useState<Key[]>([]);
  const [view, setView] = useState<View>("bind");
  const [filter, setFilter] = useState<Filter>("all");
  const [search, setSearch] = useState("");
  const [pending, setPending] = useState(false);
  const [busy, setBusy] = useState("");
  const [notice, setNotice] = useState<Notice>();
  const [open, setOpen] = useState<Open>();
  const [copied, setCopied] = useState(false);
  const secret = useRef<HTMLInputElement>(null);
  const idle = useRef(true);
  idle.current = !busy && !open;
  // When each tool's configuration last changed, and when its running copy started, in ms.
  const [changed, setChanged] = useState<Record<string, number>>({});
  const [started, setStarted] = useState<Record<string, number>>({});
  const seen = useRef<Record<string, string> | undefined>(undefined);

  function report(error: unknown) {
    const message = String(error);
    if (signedOut(message)) {
      setSession(undefined);
      setOrgId("");
      setKeys([]);
      setOpen(undefined);
    }
    setNotice({ message: t.say(message), error: true });
  }
  const host: Host = { report, notify: (message) => setNotice({ message, error: false }) };

  async function run(label: string, action: () => Promise<unknown>, success?: string) {
    setBusy(label);
    setNotice(undefined);
    try {
      await action();
      if (success) setNotice({ message: success, error: false });
    } catch (error) {
      report(error);
    } finally {
      setBusy("");
    }
  }

  async function refreshTools() {
    const list = await rpc<Tool[]>("list_tools");
    // A connection that was added, replaced or removed, here or by another program.
    const now: Record<string, string> = Object.fromEntries(list.map((tool) => [tool.id, tool.applied ? JSON.stringify({ ...tool.applied, conflict: undefined }) : ""]));
    const before = seen.current;
    seen.current = now;
    if (before) touch(list, list.filter((tool) => before[tool.id] !== undefined && before[tool.id] !== now[tool.id]).map((tool) => tool.id));
    setTools(list);
    void refreshRunning();
  }
  /** Marks the tools, and the tools that read the same configuration, as changed just now. */
  function touch(list: Tool[], ids: string[]) {
    const all = new Set(ids.flatMap((id) => [id, ...list.filter((tool) => tool.shares === id || list.find((other) => other.id === id)?.shares === tool.id).map((tool) => tool.id)]));
    if (!all.size) return;
    const at = Date.now();
    setChanged((current) => ({ ...current, ...Object.fromEntries([...all].map((id) => [id, at])) }));
  }
  async function refreshRunning() {
    try {
      const ages = await rpc<Record<string, number>>("running_tools");
      const at = Date.now();
      setStarted(Object.fromEntries(Object.entries(ages).map(([id, age]) => [id, at - age * 1000])));
    } catch {
      // Without process details every tool keeps its Launch button.
    }
  }
  // A running copy that started before the last change still has the old configuration.
  // `ps` counts whole seconds, so a copy started within the same second counts as new.
  const stale = (tool: Tool) => changed[tool.id] !== undefined && started[tool.id] !== undefined && started[tool.id] < changed[tool.id] - 1500;
  async function loadKeys(id: string) {
    const result = await rpc<{ keys: Key[] }>("team_keys", { orgId: id });
    setOrgId(id);
    setKeys(result.keys);
  }
  async function loadSession() {
    const current = await rpc<Session>("desktop_session");
    setSession(current);
    if (current.org) await loadKeys(current.org.id);
  }

  useEffect(() => {
    refreshTools().catch((error) => {
      setTools([]);
      report(error);
    });
    // A saved sign-in is picked up again; having none is not an error.
    loadSession().catch((error) => {
      if (!signedOut(String(error))) report(error);
    });
    // Tools installed or removed while the window was in the background show up on return.
    let last = Date.now();
    const focus = () => {
      if (!idle.current || Date.now() - last < 3000) return;
      last = Date.now();
      refreshTools().catch(() => {});
    };
    window.addEventListener("focus", focus);
    return () => window.removeEventListener("focus", focus);
  }, []);

  // Picks up a tool the user quit or restarted on their own, so its button turns back to Launch.
  const watching = Object.keys(changed).length > 0;
  useEffect(() => {
    if (!watching) return;
    const timer = setInterval(() => {
      if (idle.current) void refreshRunning();
    }, 5000);
    return () => clearInterval(timer);
  }, [watching]);

  useEffect(() => {
    if (!pending) return;
    let cancelled = false;
    let timer: ReturnType<typeof setTimeout>;
    async function poll() {
      try {
        const approved = await rpc<boolean>("poll_login");
        if (cancelled) return;
        if (approved) {
          setPending(false);
          await run("account", loadSession);
          return;
        }
        timer = setTimeout(() => void poll(), 1800);
      } catch (error) {
        if (!cancelled) {
          setPending(false);
          report(error);
        }
      }
    }
    timer = setTimeout(() => void poll(), 1000);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [pending]);

  useEffect(() => {
    if (!notice || notice.error) return;
    const timer = setTimeout(() => setNotice(undefined), 4000);
    return () => clearTimeout(timer);
  }, [notice]);

  const page = (id: string) => void run("page", () => rpc("open_page", { page: id, locale: t.locale }));
  const signIn = () =>
    void run("login", async () => {
      await rpc("start_login");
      setPending(true);
    });
  const cancelSignIn = () => {
    setPending(false);
    void run("account", async () => {
      if (await rpc<boolean>("cancel_login")) await loadSession();
    });
  };
  const signOut = () =>
    void run(
      "account",
      async () => {
        await rpc("sign_out");
        setSession(undefined);
        setOrgId("");
        setKeys([]);
      },
      t("已退出登录。已经接入的工具不受影响。", "Signed out. Tools you have connected keep working."),
    );
  const switchTeam = (id: string) => void run("team", () => loadKeys(id));
  const close = () => {
    if (!busy) setOpen(undefined);
  };

  function restore(tool: Tool, force: boolean) {
    void run(
      `restore:${tool.id}`,
      async () => {
        try {
          await rpc("restore_tool", { toolId: tool.id, force });
          setOpen(undefined);
        } finally {
          await refreshTools();
        }
      },
      t.format("已恢复 {0} 原来的配置，重新启动工具后生效。", "{0} is back to its original configuration. Restart the tool for it to take effect.", tool.name),
    );
  }
  function restart(tool: Tool) {
    void run(`restart:${tool.id}`, async () => {
      const closed = await rpc<boolean | null>("restart_tool", { toolId: tool.id });
      if (closed === null) {
        setNotice({ message: t("已停止重启。", "Restart canceled."), error: false });
        void refreshRunning();
        return;
      }
      setChanged(({ [tool.id]: _, ...rest }) => rest);
      setNotice({
        message: closed
          ? t.format("已重启 {0}，新的配置已生效。", "{0} restarted with the new configuration.", tool.name)
          : t.format("已在新的终端窗口打开 {0}。之前打开的 {1} 还在用旧配置，可以退出它。", "{0} opened in a new terminal window. The {1} you had open still uses the old configuration, so you can quit it.", tool.name, tool.name),
        error: false,
      });
      void refreshRunning();
    });
  }
  function act(tool: Tool, action: Action) {
    if (action === "launch") void run(`launch:${tool.id}`, () => rpc("launch_tool", { toolId: tool.id }), t.format("正在打开 {0}…", "Opening {0}…", tool.name));
    else if (action === "restart") restart(tool);
    else if (action === "download") page(tool.id);
    else if (action === "apply") setOpen({ kind: "apply", id: tool.id });
    else if (tool.applied?.conflict) setOpen({ kind: "restore", id: tool.id });
    else restore(tool, false);
  }
  function reveal(key: Key) {
    void run(`reveal:${key.id}`, async () => {
      const value = await rpc<string>("reveal_key", { keyId: key.id, orgId });
      setCopied(false);
      setOpen({ kind: "secret", name: key.name, value });
    });
  }
  async function copy(value: string) {
    try {
      await navigator.clipboard.writeText(value);
    } catch {
      secret.current?.select();
      document.execCommand("copy");
    }
    setCopied(true);
  }

  const all = tools ?? [];
  const peer = (tool: Tool) => all.find((other) => other.id === tool.shares || other.shares === tool.id);
  const needle = search.trim().toLowerCase();
  const shown = all.filter((tool) => (filter === "all" || (filter === "installed" && tool.installed) || (filter === "applied" && tool.applied)) && `${tool.name} ${tool.vendor}`.toLowerCase().includes(needle));
  // Connected tools come first, tools that are not on this computer last.
  const groups = [
    { title: t("已安装", "Installed"), rows: [...shown.filter((tool) => tool.installed && tool.applied), ...shown.filter((tool) => tool.installed && !tool.applied)] },
    { title: t("未安装", "Not installed"), rows: shown.filter((tool) => !tool.installed) },
  ].filter((group) => group.rows.length);
  const installed = all.filter((tool) => tool.installed).length;
  const applied = all.filter((tool) => tool.applied).length;
  const active = open && (open.kind === "apply" || open.kind === "restore") ? all.find((tool) => tool.id === open.id) : undefined;
  const ready = bindable(all).length;
  const team = session?.orgs.find((org) => org.id === orgId);

  const account = !session && (
    <section className={cx(CARD, "mb-6 flex items-center gap-4 px-5 py-4")}>
      <span className="flex size-10 shrink-0 items-center justify-center rounded-xl bg-primary/10 text-primary-strong">
        <ShieldCheck className="size-5" aria-hidden="true" />
      </span>
      <div className="min-w-0 flex-1">
        <h2 className="font-display text-[15px] font-semibold">{pending ? t("请在浏览器里完成授权", "Approve the sign-in in your browser") : t("登录 dlazy 账号", "Sign in to dlazy")}</h2>
        <p className="mt-0.5 text-[13px] text-ash-600">{pending ? t("授权后回到这里，会自动完成登录。", "Come back here afterwards and you will be signed in.") : t("登录后，就能用团队的 API Key 接入本机的 AI 工具。", "Once signed in, you can connect the AI tools on this computer with your team's API keys.")}</p>
      </div>
      {pending ? (
        <Button size="md" disabled={!!busy} onClick={cancelSignIn}>
          {t("取消", "Cancel")}
        </Button>
      ) : (
        <Button size="md" variant="primary" icon={<ArrowUpRight aria-hidden="true" />} loading={busy === "login"} onClick={signIn}>
          {t("在浏览器登录", "Sign in with browser")}
        </Button>
      )}
    </section>
  );

  // A wide window has room for a side bar; a narrow one keeps the pages in a row across the top.
  const pages: { value: View; label: string; icon: ReactNode; dot?: boolean }[][] = [
    [
      { value: "bind", label: t("一键绑定", "Connect"), icon: <Zap aria-hidden="true" /> },
      { value: "tools", label: t("工具", "Tools"), icon: <Wrench aria-hidden="true" /> },
      { value: "chats", label: t("会话", "Sessions"), icon: <MessagesSquare aria-hidden="true" /> },
      { value: "library", label: t("资源库", "Library"), icon: <Shelf aria-hidden="true" /> },
      { value: "usage", label: t("用量", "Usage"), icon: <ChartColumn aria-hidden="true" /> },
    ],
    [
      { value: "keys", label: t("密钥", "Keys"), icon: <KeyRound aria-hidden="true" /> },
      { value: "settings", label: t("设置", "Settings"), icon: <Cog aria-hidden="true" />, dot: !!update.status?.latest },
    ],
  ];
  const home = (
    <button type="button" title={t("打开 dlazy.com", "Open dlazy.com")} onClick={() => page("home")} className="flex items-center gap-2 justify-self-start rounded-lg focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-primary">
      <Logo />
    </button>
  );
  const teams = (side: boolean) =>
    session &&
    session.orgs.length > 1 && <Select small up={side} end={!side} label={t("当前团队", "Current team")} placeholder={t("选择团队", "Choose a team")} value={orgId} disabled={!!busy} options={session.orgs.map((org) => ({ value: org.id, label: org.name }))} onChange={switchTeam} />;
  const member = (side: boolean) =>
    session ? (
      <Menu
        side={side}
        label={t("账号", "Account")}
        trigger={
          <>
            <span className="flex size-7 shrink-0 items-center justify-center rounded-full bg-ash-900 font-display text-xs font-semibold uppercase text-white">{session.user.name.trim().slice(0, 1) || "D"}</span>
            {side && (
              <span className="min-w-0 text-left leading-tight">
                <span className="block truncate text-[13px] font-medium text-ash-900">{session.user.name}</span>
                {team && <span className="block truncate text-[11px] font-normal text-ash-500">{team.name}</span>}
              </span>
            )}
          </>
        }
        heading={
          side ? undefined : (
            <>
              <p className="truncate text-sm font-medium">{session.user.name}</p>
              {team && <p className="truncate text-xs text-ash-500">{team.name}</p>}
            </>
          )
        }
        items={[
          { label: t("打开网页控制台", "Open the web console"), icon: <ArrowUpRight aria-hidden="true" />, onSelect: () => page("manage") },
          { label: t("退出登录", "Sign out"), icon: <LogOut aria-hidden="true" />, onSelect: signOut },
        ]}
      />
    ) : pending ? (
      <Chip tone="brand">{t("等待浏览器授权…", "Waiting for the browser…")}</Chip>
    ) : (
      <Button variant="primary" className={side ? "w-full" : undefined} loading={busy === "login"} onClick={signIn}>
        {t("登录", "Sign in")}
      </Button>
    );

  return (
    <div className="relative min-h-screen min-[1000px]:pl-[208px]">
      <div className="hero-grid pointer-events-none absolute inset-x-0 top-0 h-72" aria-hidden="true" />
      <aside className="fixed inset-y-0 left-0 z-20 hidden w-[208px] flex-col border-r border-line-light bg-ash-200/80 backdrop-blur-md min-[1000px]:flex">
        <div className="flex h-14 shrink-0 items-center px-5">{home}</div>
        <nav aria-label={t("页面", "Page")} className="scrollbar-thin min-h-0 flex-1 overflow-y-auto px-3 pb-3 pt-1">
          {pages.map((group, at) => (
            <ul key={at} className={cx("space-y-0.5", at > 0 && "mt-3 border-t border-line-light pt-3")}>
              {group.map((item) => (
                <li key={item.value}>
                  <button
                    type="button"
                    aria-current={item.value === view ? "page" : undefined}
                    onClick={() => setView(item.value)}
                    className={cx(
                      "flex h-9 w-full items-center gap-2.5 rounded-lg px-3 text-sm font-medium transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-primary [&_svg]:size-4 [&_svg]:shrink-0",
                      item.value === view ? "bg-white text-ash-900 shadow-sm ring-1 ring-black/[0.05] [&_svg]:text-primary-strong" : "text-ash-600 hover:bg-black/[0.04] hover:text-ash-900",
                    )}
                  >
                    {item.icon}
                    <span className="min-w-0 flex-1 truncate text-left">{item.label}</span>
                    {item.dot && <span className="size-1.5 rounded-full bg-primary" />}
                  </button>
                </li>
              ))}
            </ul>
          ))}
        </nav>
        <div className="shrink-0 space-y-2 border-t border-line-light p-3">
          {teams(true)}
          {member(true)}
        </div>
      </aside>

      <header className="sticky top-0 z-20 border-b border-line-light bg-ash-200/80 backdrop-blur-md min-[1000px]:hidden">
        <div className="mx-auto grid h-14 max-w-[1080px] grid-cols-[1fr_auto_1fr] items-center gap-3 px-6">
          {home}
          <Segmented small label={t("页面", "Page")} value={view} onChange={setView} options={pages.flat().map(({ value, label, dot }) => ({ value, label, dot }))} />
          <div className="flex min-w-0 items-center justify-end gap-2">{member(false)}</div>
        </div>
      </header>

      <main className="relative mx-auto max-w-[1080px] px-6 pb-20 pt-10">
        {busy.startsWith("restart:") && (
          <div role="status" className="mb-4 flex items-center justify-between gap-3 rounded-lg border border-line-light p-3 text-sm">
            {t("正在重启工具…", "Restarting tool…")}
            <Button onClick={() => void rpc("cancel_restart").catch(report)}>{t("停止重启", "Cancel restart")}</Button>
          </div>
        )}
        {view === "settings" ? (
          <Settings page={page} report={report} />
        ) : view === "tools" ? (
          <Toolbox tools={tools} refresh={refreshTools} page={page} launch={(tool, action) => act(tool, action)} stale={stale} busy={busy} host={host} />
        ) : view === "chats" ? (
          <Sessions host={host} />
        ) : view === "library" ? (
          <Library host={host} />
        ) : view === "usage" ? (
          <Usage page={page} />
        ) : view === "bind" ? (
          <>
            <PageHead eyebrow={t("桌面版", "Desktop")} title={t("为 AI 工具接入 dlazy", "Connect your AI tools to dlazy")} text={t("选一把 API Key，一键写进本机的 AI 工具。不想用了，随时一键恢复原样。", "Pick an API key and write it into the AI tools on this computer in one click. One more click puts everything back.")}>
              <Figures
                rows={[
                  [t("已安装", "Installed"), tools ? installed : "–"],
                  [t("已接入", "Connected"), tools ? applied : "–"],
                ]}
              />
            </PageHead>

            {account}

            <div className="mb-3 flex items-center justify-between gap-3">
              <Segmented
                small
                label={t("筛选工具", "Filter tools")}
                value={filter}
                onChange={setFilter}
                options={[
                  { value: "all", label: t("全部", "All"), count: all.length },
                  { value: "installed", label: t("已安装", "Installed"), count: installed },
                  { value: "applied", label: t("已接入", "Connected"), count: applied },
                ]}
              />
              <div className="flex items-center gap-1">
                <SearchBox label={t("搜索工具", "Search tools")} value={search} onChange={setSearch} />
                <IconButton label={t("重新检测本机工具", "Look for tools again")} loading={busy === "detect"} disabled={!!busy} onClick={() => void run("detect", refreshTools)}>
                  <RefreshCw aria-hidden="true" />
                </IconButton>
                <Button variant="primary" className="ml-1" icon={<Zap aria-hidden="true" />} disabled={!!busy || !ready} title={tools && !ready ? t("本机没有可以接入的工具", "No tool on this computer can be connected") : undefined} onClick={() => setOpen({ kind: "bind" })}>
                  {t("一键绑定", "Connect in one go")}
                </Button>
              </div>
            </div>

            {!tools && slowTools ? (
              <div className={cx(CARD, "flex items-center justify-between gap-4 px-5 py-4")}>
                <p role="status" className="text-sm text-ash-600">{t("检测本机工具耗时较长，可以刷新重试。", "Looking for tools is taking longer than expected.")}</p>
                <Button icon={<RefreshCw aria-hidden="true" />} onClick={() => window.location.reload()}>
                  {t("刷新重试", "Reload and retry")}
                </Button>
              </div>
            ) : !tools ? (
              <Loading label={t("正在检测本机工具", "Looking for tools on this computer")} rows={5} />
            ) : groups.length ? (
              groups.map((group) => (
                <section key={group.title} className="mb-6 animate-fade-up">
                  {filter === "all" && (
                    <h2 className="label mb-2 px-1">
                      {group.title} · {group.rows.length}
                    </h2>
                  )}
                  <ul className={CARD}>
                    {group.rows.map((tool) => (
                      <ToolRow key={tool.id} tool={tool} peer={peer(tool)} stale={stale(tool)} busy={busy} act={(action) => act(tool, action)} />
                    ))}
                  </ul>
                </section>
              ))
            ) : (
              <p className={cx(CARD, "px-5 py-12 text-center text-sm text-ash-600")}>{needle
                  ? t.format("没有找到“{0}”。", "Nothing found for \"{0}\".", search.trim())
                  : filter === "applied"
                    ? t("还没有接入任何工具。", "No tools are connected yet.")
                    : filter === "installed"
                      ? t("没有检测到已安装的工具，可以在“全部”里下载安装。", "No installed tools were found. You can get them under All.")
                      : t("没有可用的工具。", "No tools available.")}</p>
            )}
          </>
        ) : (
          <>
            <div className="mb-8">
              <p className="eyebrow">{t("团队", "Teams")}</p>
              <h1 className="mt-3 font-display text-[34px] font-bold leading-[1.1] tracking-tight">
                {t("团队与 API Key", "Teams and API keys")}
              </h1>
              <p className="mt-3 max-w-xl text-[15px] leading-6 text-ash-600">{t("切换团队，查看可以用来接入 AI 工具的 API Key。", "Switch teams and see the API keys you can connect AI tools with.")}</p>
            </div>

            {account}

            {session && (
              <div className="grid animate-fade-up grid-cols-[250px_1fr] items-start gap-5 max-[760px]:grid-cols-1">
                <section>
                  <h2 className="label mb-2 px-1">
                    {t("我的团队", "My teams")} · {session.orgs.length}
                  </h2>
                  <ul className={CARD}>
                    {session.orgs.map((org) => (
                      <li key={org.id} className="border-b border-line-light last:border-b-0">
                        <button
                          type="button"
                          aria-pressed={org.id === orgId}
                          disabled={!!busy}
                          onClick={() => org.id !== orgId && switchTeam(org.id)}
                          className="flex w-full items-center gap-3 px-4 py-3 text-left transition-colors hover:bg-black/[0.03] focus-visible:bg-black/[0.03] focus-visible:outline-none"
                        >
                          <span className={cx("flex size-8 shrink-0 items-center justify-center rounded-lg font-display text-sm font-bold uppercase", org.id === orgId ? "bg-primary/10 text-primary-strong" : "bg-ash-300 text-ash-600")}>{org.name.trim().slice(0, 1)}</span>
                          <span className="min-w-0 flex-1">
                            <span className="block truncate text-sm font-medium">{org.name}</span>
                            <span className="block text-xs text-ash-500">{role(org.role, t)}</span>
                          </span>
                          {org.id === orgId && <Check className="size-4 shrink-0 text-primary" aria-hidden="true" />}
                        </button>
                      </li>
                    ))}
                    {!session.orgs.length && <li className="px-4 py-8 text-center text-sm text-ash-600">{t("你还没有加入任何团队。", "You are not in any team yet.")}</li>}
                  </ul>
                </section>

                <section>
                  <div className="mb-2 flex items-center justify-between px-1">
                    <h2 className="label">API Key · {keys.length}</h2>
                    <button type="button" onClick={() => page("manage")} className="inline-flex items-center gap-1 text-[13px] font-medium text-primary-strong hover:text-primary">
                      {t("在网页管理", "Manage on the web")}
                      <ArrowUpRight className="size-3.5" aria-hidden="true" />
                    </button>
                  </div>
                  <ul className={cx(CARD, busy === "team" && "opacity-60")}>
                    {keys.map((key) => (
                      <li key={key.id} className={ROW}>
                        <span className="flex size-10 shrink-0 items-center justify-center rounded-xl border border-line-light text-ash-600">
                          <KeyRound className="size-[18px]" aria-hidden="true" />
                        </span>
                        <div className="min-w-0 flex-1">
                          <div className="flex items-center gap-2">
                            <h3 className="truncate font-display text-[15px] font-semibold">{key.name}</h3>
                            {key.expired ? <Chip tone="danger">{t("已过期", "Expired")}</Chip> : !key.enabled ? <Chip>{t("已停用", "Disabled")}</Chip> : usable(key) ? <Chip tone="success">{t("可用", "Usable")}</Chip> : <Chip>{t("团队成员创建", "A teammate's")}</Chip>}
                          </div>
                          <p className="mt-0.5 truncate font-mono text-xs text-ash-500">
                            {key.key_prefix}••••{key.key_last4}
                          </p>
                        </div>
                        {key.is_mine && (
                          <Button loading={busy === `reveal:${key.id}`} disabled={!!busy} onClick={() => reveal(key)}>
                            {t("查看", "Show")}
                          </Button>
                        )}
                      </li>
                    ))}
                    {!keys.length && (
                      <li className="px-5 py-12 text-center">
                        <p className="text-sm text-ash-600">{!orgId ? t("选择一个团队，查看它的 API Key。", "Choose a team to see its API keys.") : busy === "team" ? t("正在读取 API Key…", "Reading API keys…") : t("这个团队还没有你能查看的 API Key。", "This team has no API keys you can see yet.")}</p>
                        {orgId && busy !== "team" && (
                          <Button className="mt-4" icon={<ArrowUpRight aria-hidden="true" />} onClick={() => page("manage")}>
                            {t("去网页创建", "Create on the web")}
                          </Button>
                        )}
                      </li>
                    )}
                  </ul>
                  <p className="mt-3 px-1 text-xs leading-5 text-ash-500">{t("只有你自己创建、且未停用和过期的 API Key 才能接入工具。", "Only API keys you created yourself, that are enabled and not expired, can be connected to a tool.")}</p>
                </section>
              </div>
            )}
          </>
        )}
      </main>

      {open?.kind === "apply" && active && (
        <ApplyDialog
          tool={active}
          peer={peer(active)}
          session={session}
          orgId={orgId}
          keys={keys}
          loading={busy === "team"}
          switchTeam={switchTeam}
          signIn={signIn}
          manage={() => page("manage")}
          close={() => setOpen(undefined)}
          done={() => {
            setOpen(undefined);
            // Also when the same key and model were chosen again.
            touch(all, [active.id]);
            setNotice({ message: t.format("{0} 已接入 dlazy，重新启动工具后生效。", "{0} is connected to dlazy. Restart the tool for it to take effect.", active.name), error: false });
            refreshTools().catch(report);
          }}
          failed={(message) => {
            if (signedOut(message)) report(message);
            refreshTools().catch(() => {});
          }}
        />
      )}

      {open?.kind === "bind" && (
        <BindDialog
          tools={all}
          session={session}
          orgId={orgId}
          keys={keys}
          loading={busy === "team"}
          switchTeam={switchTeam}
          signIn={signIn}
          manage={() => page("manage")}
          close={() => setOpen(undefined)}
          changed={() => void refreshTools().catch(() => {})}
          expired={report}
        />
      )}

      {open?.kind === "restore" && active && (
        <Dialog
          title={t.format("恢复 {0}", "Restore {0}", active.name)}
          lead={<ToolIcon tool={active} />}
          close={close}
          footer={
            <>
              <Button size="md" variant="ghost" disabled={!!busy} onClick={close}>
                {t("保留当前配置", "Keep it as it is")}
              </Button>
              <Button size="md" variant="primary" loading={busy === `restore:${active.id}`} onClick={() => restore(active, true)}>
                {t("恢复原配置", "Restore the original")}
              </Button>
            </>
          }
        >
          <p className="text-sm leading-6 text-ash-600">{t.format("{0} 的配置在接入之后又被修改过。恢复会回到接入之前的样子，这些改动会被覆盖。", "{0}'s configuration was changed after it was connected. Restoring goes back to how it was before connecting, and those changes are lost.", active.name)}</p>
        </Dialog>
      )}

      {open?.kind === "secret" && (
        <Dialog
          title={open.name}
          lead={
            <span className="flex size-10 shrink-0 items-center justify-center rounded-xl border border-line-light text-ash-600">
              <KeyRound className="size-[18px]" aria-hidden="true" />
            </span>
          }
          close={close}
          footer={
            <>
              <Button size="md" variant="ghost" onClick={close}>
                {t("完成", "Done")}
              </Button>
              <Button size="md" variant="primary" icon={copied ? <Check aria-hidden="true" /> : <Copy aria-hidden="true" />} onClick={() => void copy(open.value)}>
                {copied ? t("已复制", "Copied") : t("复制", "Copy")}
              </Button>
            </>
          }
        >
          <p className="text-sm leading-6 text-ash-600">{t("这是完整的 API Key，请妥善保管，不要发给别人。", "This is the whole API key. Keep it safe and do not send it to anyone.")}</p>
          <input ref={secret} readOnly name="secret" aria-label={t("完整 API Key", "The whole API key")} value={open.value} onFocus={(event) => event.target.select()} className="mt-3 h-10 w-full rounded-lg border border-line-medium bg-ash-100 px-3 font-mono text-[13px] outline-none focus:border-line-strong" />
        </Dialog>
      )}

      {notice && <Toast notice={notice} close={() => setNotice(undefined)} />}
    </div>
  );
}

function DesktopWindow() {
  useLayoutEffect(() => {
    document.getElementById("startup")?.setAttribute("hidden", "");
    window.dispatchEvent(new Event("dlazy:ready"));
  }, []);

  // The tray panel is the same page opened with the #panel fragment.
  return location.hash === "#panel" ? <Panel /> : <App />;
}

createRoot(document.getElementById("root")!).render(<DesktopWindow />);
