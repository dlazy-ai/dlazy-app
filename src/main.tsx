import { ArrowUpRight, Check, Copy, Download, KeyRound, LogOut, Play, RefreshCw, RotateCcw, Search, ShieldCheck, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { rpc, signedOut, usable, type Key, type Session, type Tool } from "./api";
import { ApplyDialog } from "./apply";
import { Panel } from "./panel";
import { Logo, ToolIcon } from "./brand";
import { Button, Chip, Dialog, IconButton, Menu, Segmented, Select, Toast, cx, type Notice } from "./ui";
import "./style.css";

type View = "tools" | "keys";
type Filter = "all" | "installed" | "applied";
type Open = { kind: "apply" | "restore"; id: string } | { kind: "secret"; name: string; value: string };

const ROLES: Record<string, string> = { owner: "所有者", admin: "管理员", member: "成员" };
const CARD = "overflow-hidden rounded-2xl border border-line-light bg-white";
const ROW = "flex items-center gap-4 border-b border-line-light px-5 py-3.5 last:border-b-0";

function ToolRow({ tool, peer, busy, act }: { tool: Tool; peer?: Tool; busy: string; act: (action: "launch" | "download" | "apply" | "restore") => void }) {
  const applied = tool.applied;
  const kind = tool.desktop ? "桌面应用" : "命令行工具";
  return (
    <li className={cx(ROW, "transition-colors hover:bg-black/[0.02]")}>
      <ToolIcon tool={tool} faded={!tool.installed} />
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2">
          <h3 className={cx("truncate font-display text-[15px] font-semibold", !tool.installed && "text-ash-700")}>{tool.name}</h3>
          {applied && !applied.conflict && (
            <Chip tone="success">
              <Check aria-hidden="true" />
              已接入
            </Chip>
          )}
          {applied?.conflict && <Chip tone="warning" title="接入后，这个工具的配置又被别的程序改过。">配置已被外部修改</Chip>}
          {tool.config_error && (
            <Chip tone="danger" title={tool.config_error}>
              恢复记录异常
            </Chip>
          )}
        </div>
        <p className="mt-0.5 truncate text-[13px] text-ash-600">
          {[...(applied ? [applied.team_name, applied.key_name, applied.model ?? "默认模型"] : [tool.vendor, kind]), tool.shares && peer && `与 ${peer.name} 共用配置`].filter(Boolean).join(" · ")}
        </p>
      </div>
      <div className="flex shrink-0 items-center gap-1.5">
        {tool.installed ? (
          <Button variant="ghost" icon={<Play aria-hidden="true" />} loading={busy === `launch:${tool.id}`} disabled={!!busy} onClick={() => act("launch")}>
            启动
          </Button>
        ) : (
          <Button icon={<Download aria-hidden="true" />} disabled={!!busy} onClick={() => act("download")}>
            下载安装
          </Button>
        )}
        {applied ? (
          <>
            {tool.installed && !applied.conflict && (
              <Button variant="ghost" disabled={!!busy} onClick={() => act("apply")}>
                更换
              </Button>
            )}
            <Button icon={<RotateCcw aria-hidden="true" />} loading={busy === `restore:${tool.id}`} disabled={!!busy} onClick={() => act("restore")}>
              恢复
            </Button>
          </>
        ) : (
          tool.installed &&
          tool.protocol && (
            <Button variant="primary" className="min-w-16" disabled={!!busy || !!tool.config_error} onClick={() => act("apply")}>
              接入
            </Button>
          )
        )}
      </div>
    </li>
  );
}

function App() {
  const [tools, setTools] = useState<Tool[]>();
  const [session, setSession] = useState<Session>();
  const [orgId, setOrgId] = useState("");
  const [keys, setKeys] = useState<Key[]>([]);
  const [view, setView] = useState<View>("tools");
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

  function report(error: unknown) {
    const message = String(error);
    if (signedOut(message)) {
      setSession(undefined);
      setOrgId("");
      setKeys([]);
      setOpen(undefined);
    }
    setNotice({ message, error: true });
  }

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
    setTools(await rpc<Tool[]>("list_tools"));
  }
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

  const page = (id: string) => void run("page", () => rpc("open_page", { page: id }));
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
      "已退出登录。已经接入的工具不受影响。",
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
      `已恢复 ${tool.name} 原来的配置，重新启动工具后生效。`,
    );
  }
  function act(tool: Tool, action: "launch" | "download" | "apply" | "restore") {
    if (action === "launch") void run(`launch:${tool.id}`, () => rpc("launch_tool", { toolId: tool.id }), `正在打开 ${tool.name}…`);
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
    { title: "已安装", rows: [...shown.filter((tool) => tool.installed && tool.applied), ...shown.filter((tool) => tool.installed && !tool.applied)] },
    { title: "未安装", rows: shown.filter((tool) => !tool.installed) },
  ].filter((group) => group.rows.length);
  const installed = all.filter((tool) => tool.installed).length;
  const applied = all.filter((tool) => tool.applied).length;
  const active = open && open.kind !== "secret" ? all.find((tool) => tool.id === open.id) : undefined;
  const team = session?.orgs.find((org) => org.id === orgId);

  const account = !session && (
    <section className={cx(CARD, "mb-6 flex items-center gap-4 px-5 py-4")}>
      <span className="flex size-10 shrink-0 items-center justify-center rounded-xl bg-primary/10 text-primary-strong">
        <ShieldCheck className="size-5" aria-hidden="true" />
      </span>
      <div className="min-w-0 flex-1">
        <h2 className="font-display text-[15px] font-semibold">{pending ? "请在浏览器里完成授权" : "登录 dlazy 账号"}</h2>
        <p className="mt-0.5 text-[13px] text-ash-600">{pending ? "授权后回到这里，会自动完成登录。" : "登录后，就能用团队的 API Key 接入本机的 AI 工具。"}</p>
      </div>
      {pending ? (
        <Button size="md" disabled={!!busy} onClick={cancelSignIn}>
          取消
        </Button>
      ) : (
        <Button size="md" variant="primary" icon={<ArrowUpRight aria-hidden="true" />} loading={busy === "login"} onClick={signIn}>
          在浏览器登录
        </Button>
      )}
    </section>
  );

  return (
    <div className="relative min-h-screen">
      <div className="hero-grid pointer-events-none absolute inset-x-0 top-0 h-72" aria-hidden="true" />
      <header className="sticky top-0 z-20 border-b border-line-light bg-ash-200/80 backdrop-blur-md">
        <div className="mx-auto grid h-14 max-w-[960px] grid-cols-[1fr_auto_1fr] items-center gap-3 px-6">
          <button type="button" title="打开 dlazy.com" onClick={() => page("home")} className="flex items-center gap-2 justify-self-start rounded-lg focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-primary">
            <Logo />
          </button>
          <Segmented
            label="页面"
            value={view}
            onChange={setView}
            options={[
              { value: "tools", label: "AI 工具" },
              { value: "keys", label: "团队与密钥" },
            ]}
          />
          <div className="flex min-w-0 items-center justify-end gap-2">
            {session ? (
              <>
                {session.orgs.length > 1 && (
                  <div className="w-36 min-w-0 max-[760px]:hidden">
                    <Select small end label="当前团队" placeholder="选择团队" value={orgId} disabled={!!busy} options={session.orgs.map((org) => ({ value: org.id, label: org.name }))} onChange={switchTeam} />
                  </div>
                )}
                <Menu
                  label="账号"
                  trigger={<span className="flex size-7 items-center justify-center rounded-full bg-ash-900 font-display text-xs font-semibold uppercase text-white">{session.user.name.trim().slice(0, 1) || "D"}</span>}
                  heading={
                    <>
                      <p className="truncate text-sm font-medium">{session.user.name}</p>
                      {team && <p className="truncate text-xs text-ash-500">{team.name}</p>}
                    </>
                  }
                  items={[
                    { label: "打开网页控制台", icon: <ArrowUpRight aria-hidden="true" />, onSelect: () => page("manage") },
                    { label: "退出登录", icon: <LogOut aria-hidden="true" />, onSelect: signOut },
                  ]}
                />
              </>
            ) : pending ? (
              <Chip tone="brand">等待浏览器授权…</Chip>
            ) : (
              <Button variant="primary" loading={busy === "login"} onClick={signIn}>
                登录
              </Button>
            )}
          </div>
        </div>
      </header>

      <main className="relative mx-auto max-w-[960px] px-6 pb-20 pt-10">
        {view === "tools" ? (
          <>
            <div className="mb-8 flex items-end justify-between gap-6">
              <div className="min-w-0">
                <p className="eyebrow">Desktop</p>
                <h1 className="mt-3 text-balance font-display text-[34px] font-bold leading-[1.1] tracking-tight">
                  为 AI 工具接入 <span className="font-pixel font-normal tracking-normal text-primary">dlazy</span>
                </h1>
                <p className="mt-3 max-w-xl text-[15px] leading-6 text-ash-600">选一把 API Key，一键写进本机的 AI 工具。不想用了，随时一键恢复原样。</p>
              </div>
              <dl className="flex shrink-0 gap-7 pb-1 max-[720px]:hidden">
                {[
                  ["已安装", installed],
                  ["已接入", applied],
                ].map(([label, count]) => (
                  <div key={label} className="text-right">
                    <dd className="font-display text-2xl font-bold tabular-nums">{tools ? count : "–"}</dd>
                    <dt className="text-[10px] uppercase tracking-wider text-ash-500">{label}</dt>
                  </div>
                ))}
              </dl>
            </div>

            {account}

            <div className="mb-3 flex items-center justify-between gap-3">
              <Segmented
                small
                label="筛选工具"
                value={filter}
                onChange={setFilter}
                options={[
                  { value: "all", label: "全部", count: all.length },
                  { value: "installed", label: "已安装", count: installed },
                  { value: "applied", label: "已接入", count: applied },
                ]}
              />
              <div className="flex items-center gap-1">
                <label className="flex h-8 w-48 items-center gap-2 rounded-lg border border-line-medium bg-white px-2.5 focus-within:border-line-strong">
                  <Search className="size-3.5 shrink-0 text-ash-500" aria-hidden="true" />
                  <input name="search" aria-label="搜索工具" placeholder="搜索工具" value={search} onChange={(event) => setSearch(event.target.value)} className="w-full min-w-0 bg-transparent text-[13px] outline-none placeholder:text-ash-500" />
                  {search && (
                    <button type="button" aria-label="清空搜索" onClick={() => setSearch("")} className="text-ash-500 hover:text-ash-900">
                      <X className="size-3.5" aria-hidden="true" />
                    </button>
                  )}
                </label>
                <IconButton label="重新检测本机工具" loading={busy === "detect"} disabled={!!busy} onClick={() => void run("detect", refreshTools)}>
                  <RefreshCw aria-hidden="true" />
                </IconButton>
              </div>
            </div>

            {!tools ? (
              <ul className={CARD} aria-label="正在检测本机工具">
                {[0, 1, 2, 3, 4].map((row) => (
                  <li key={row} className={cx(ROW, "animate-pulse")}>
                    <span className="size-10 rounded-xl bg-ash-300" />
                    <span className="flex-1 space-y-2">
                      <span className="block h-3.5 w-36 rounded bg-ash-300" />
                      <span className="block h-3 w-52 rounded bg-ash-300/70" />
                    </span>
                  </li>
                ))}
              </ul>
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
                      <ToolRow key={tool.id} tool={tool} peer={peer(tool)} busy={busy} act={(action) => act(tool, action)} />
                    ))}
                  </ul>
                </section>
              ))
            ) : (
              <p className={cx(CARD, "px-5 py-12 text-center text-sm text-ash-600")}>{needle ? `没有找到“${search.trim()}”。` : filter === "applied" ? "还没有接入任何工具。" : filter === "installed" ? "没有检测到已安装的工具，可以在“全部”里下载安装。" : "没有可用的工具。"}</p>
            )}
          </>
        ) : (
          <>
            <div className="mb-8">
              <p className="eyebrow">Teams</p>
              <h1 className="mt-3 font-display text-[34px] font-bold leading-[1.1] tracking-tight">
                团队与 <span className="font-pixel font-normal tracking-normal text-primary">API Key</span>
              </h1>
              <p className="mt-3 max-w-xl text-[15px] leading-6 text-ash-600">切换团队，查看可以用来接入 AI 工具的 API Key。</p>
            </div>

            {account}

            {session && (
              <div className="grid animate-fade-up grid-cols-[250px_1fr] items-start gap-5 max-[760px]:grid-cols-1">
                <section>
                  <h2 className="label mb-2 px-1">我的团队 · {session.orgs.length}</h2>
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
                            <span className="block text-xs text-ash-500">{ROLES[org.role] ?? org.role}</span>
                          </span>
                          {org.id === orgId && <Check className="size-4 shrink-0 text-primary" aria-hidden="true" />}
                        </button>
                      </li>
                    ))}
                    {!session.orgs.length && <li className="px-4 py-8 text-center text-sm text-ash-600">你还没有加入任何团队。</li>}
                  </ul>
                </section>

                <section>
                  <div className="mb-2 flex items-center justify-between px-1">
                    <h2 className="label">API Key · {keys.length}</h2>
                    <button type="button" onClick={() => page("manage")} className="inline-flex items-center gap-1 text-[13px] font-medium text-primary-strong hover:text-primary">
                      在网页管理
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
                            {key.expired ? <Chip tone="danger">已过期</Chip> : !key.enabled ? <Chip>已停用</Chip> : usable(key) ? <Chip tone="success">可用</Chip> : <Chip>团队成员创建</Chip>}
                          </div>
                          <p className="mt-0.5 truncate font-mono text-xs text-ash-500">
                            {key.key_prefix}••••{key.key_last4}
                          </p>
                        </div>
                        {key.is_mine && (
                          <Button loading={busy === `reveal:${key.id}`} disabled={!!busy} onClick={() => reveal(key)}>
                            查看
                          </Button>
                        )}
                      </li>
                    ))}
                    {!keys.length && (
                      <li className="px-5 py-12 text-center">
                        <p className="text-sm text-ash-600">{!orgId ? "选择一个团队，查看它的 API Key。" : busy === "team" ? "正在读取 API Key…" : "这个团队还没有你能查看的 API Key。"}</p>
                        {orgId && busy !== "team" && (
                          <Button className="mt-4" icon={<ArrowUpRight aria-hidden="true" />} onClick={() => page("manage")}>
                            去网页创建
                          </Button>
                        )}
                      </li>
                    )}
                  </ul>
                  <p className="mt-3 px-1 text-xs leading-5 text-ash-500">只有你自己创建、且未停用和过期的 API Key 才能接入工具。</p>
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
            setNotice({ message: `${active.name} 已接入 dlazy，重新启动工具后生效。`, error: false });
            refreshTools().catch(report);
          }}
          failed={(message) => {
            if (signedOut(message)) report(message);
            refreshTools().catch(() => {});
          }}
        />
      )}

      {open?.kind === "restore" && active && (
        <Dialog
          title={`恢复 ${active.name}`}
          lead={<ToolIcon tool={active} />}
          close={close}
          footer={
            <>
              <Button size="md" variant="ghost" disabled={!!busy} onClick={close}>
                保留当前配置
              </Button>
              <Button size="md" variant="primary" loading={busy === `restore:${active.id}`} onClick={() => restore(active, true)}>
                恢复原配置
              </Button>
            </>
          }
        >
          <p className="text-sm leading-6 text-ash-600">{active.name} 的配置在接入之后又被修改过。恢复会回到接入之前的样子，这些改动会被覆盖。</p>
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
                完成
              </Button>
              <Button size="md" variant="primary" icon={copied ? <Check aria-hidden="true" /> : <Copy aria-hidden="true" />} onClick={() => void copy(open.value)}>
                {copied ? "已复制" : "复制"}
              </Button>
            </>
          }
        >
          <p className="text-sm leading-6 text-ash-600">这是完整的 API Key，请妥善保管，不要发给别人。</p>
          <input ref={secret} readOnly name="secret" aria-label="完整 API Key" value={open.value} onFocus={(event) => event.target.select()} className="mt-3 h-10 w-full rounded-lg border border-line-medium bg-ash-100 px-3 font-mono text-[13px] outline-none focus:border-line-strong" />
        </Dialog>
      )}

      {notice && <Toast notice={notice} close={() => setNotice(undefined)} />}
    </div>
  );
}

// The tray panel is the same page opened as `index.html#panel`.
createRoot(document.getElementById("root")!).render(location.hash === "#panel" ? <Panel /> : <App />);
