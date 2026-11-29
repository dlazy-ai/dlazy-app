import { AppWindow, Power } from "lucide-react";
import { useEffect, useState } from "react";
import { rpc, signedOut, type Activity, type Session, type Tool } from "./api";
import { ToolIcon } from "./brand";
import { useT, type T } from "./i18n";
import { Button, IconButton, cx } from "./ui";

const usd = (value: number) => value.toLocaleString("en-US", { style: "currency", currency: "USD", minimumFractionDigits: 2, maximumFractionDigits: value && Math.abs(value) < 1 ? 4 : 2 });
const compact = (value: number) => new Intl.NumberFormat("en-US", { notation: "compact", maximumFractionDigits: 1 }).format(value);

function ago(iso: string, t: T) {
  const minutes = Math.floor((Date.now() - new Date(iso).getTime()) / 60000);
  if (minutes < 1) return t("刚刚", "just now");
  if (minutes < 60) return t(`${minutes} 分钟前`, `${minutes} min ago`);
  return t(`${Math.floor(minutes / 60)} 小时前`, `${Math.floor(minutes / 60)} h ago`);
}

function Figure({ label, value, note }: { label: string; value: string; note?: string }) {
  return (
    <div className="min-w-0 flex-1 px-3 py-2.5 first:pl-0 last:pr-0">
      <dt className="text-[11px] text-ash-500">{label}</dt>
      <dd className="mt-0.5 truncate font-display text-[15px] font-semibold tabular-nums">{value}</dd>
      {note && <dd className="truncate text-[11px] text-destructive">{note}</dd>}
    </div>
  );
}

/** The small window shown while the pointer rests on the tray icon. */
export function Panel() {
  const t = useT();
  // `null` is signed out, `undefined` is not known yet.
  const [session, setSession] = useState<Session | null>();
  const [activity, setActivity] = useState<Activity>();
  const [tools, setTools] = useState<Tool[]>([]);
  const [stale, setStale] = useState(false);

  useEffect(() => {
    let current = 0;
    const load = async () => {
      const turn = ++current;
      const [who, usage, list] = await Promise.allSettled([rpc<Session>("desktop_session"), rpc<Activity>("activity"), rpc<Tool[]>("list_tools")]);
      if (turn !== current) return;
      if (list.status === "fulfilled") setTools(list.value.filter((tool) => tool.applied));
      if (who.status === "fulfilled") setSession(who.value);
      else if (signedOut(String(who.reason))) {
        setSession(null);
        setActivity(undefined);
      }
      if (usage.status === "fulfilled") setActivity(usage.value);
      // Earlier figures stay on screen when dlazy cannot be reached.
      setStale(who.status === "rejected" && !signedOut(String(who.reason)) ? true : who.status === "fulfilled" && usage.status === "rejected");
    };
    void load();
    // Sent by the tray each time the panel appears.
    window.addEventListener("dlazy:show", load);
    return () => window.removeEventListener("dlazy:show", load);
  }, []);

  const shown = tools.slice(0, tools.length > 7 ? 6 : 7);
  return (
    <div className="flex h-screen flex-col overflow-hidden border border-line-medium bg-white">
      <header className="flex items-center gap-2.5 border-b border-line-light py-2.5 pl-4 pr-2.5">
        <img src="/dlazy.svg" width={28} height={28} alt="" className="size-7 shrink-0" />
        <div className="min-w-0 flex-1">
          <p className="truncate font-display text-sm font-semibold">{session?.user.name ?? "dlazy"}</p>
          <p className="truncate text-xs text-ash-500">{session ? (session.org?.name ?? t("未选择团队", "No team chosen")) : session === null ? t("未登录", "Signed out") : t("正在读取…", "Loading…")}</p>
        </div>
        <IconButton label={t("打开 dlazy", "Open dlazy")} onClick={() => void rpc("show_main")}>
          <AppWindow aria-hidden="true" />
        </IconButton>
        <IconButton label={t("退出 dlazy", "Quit dlazy")} className="hover:bg-destructive/10 hover:text-destructive" onClick={() => void rpc("quit")}>
          <Power aria-hidden="true" />
        </IconButton>
      </header>

      <main className="min-h-0 flex-1 px-4">
        {session === null ? (
          <div className="flex h-full flex-col items-center justify-center text-center">
            <p className="font-display text-[15px] font-semibold">{t("登录后查看用量", "Sign in to see your usage")}</p>
            <p className="mt-1 text-[13px] leading-5 text-ash-600">{t("余额和最近 24 小时的调用会显示在这里。", "Your balance and the last 24 hours of requests show up here.")}</p>
            <Button className="mt-4" variant="primary" onClick={() => void rpc("show_main")}>
              {t("打开 dlazy 登录", "Open dlazy to sign in")}
            </Button>
          </div>
        ) : (
          <div className={cx("transition-opacity", !activity && "opacity-40")} aria-busy={!activity && !stale}>
            <section className="pt-3.5">
              <h2 className="text-[11px] text-ash-500">{t("团队余额", "Team balance")}</h2>
              <p className="mt-0.5 font-display text-[26px] font-bold leading-8 tabular-nums tracking-tight">{activity && activity.balance !== null ? usd(activity.balance) : "—"}</p>
            </section>
            <section className="mt-3">
              <h2 className="label">{t("近 24 小时 · 我的调用", "Last 24 hours · my requests")}</h2>
              <dl className="mt-1 flex divide-x divide-line-light border-y border-line-light">
                <Figure label={t("请求", "Requests")} value={activity ? compact(activity.requests) : "—"} note={activity?.failed ? t(`${compact(activity.failed)} 次失败`, `${compact(activity.failed)} failed`) : undefined} />
                <Figure label={t("花费", "Spend")} value={activity ? usd(activity.cost) : "—"} />
                <Figure label="Tokens" value={activity ? compact(activity.tokens) : "—"} />
              </dl>
              <p className="mt-2 truncate text-xs text-ash-600">
                {stale ? (
                  <span className="text-warning">{t("暂时无法读取最新用量", "The latest usage cannot be read right now")}</span>
                ) : !activity ? (
                  t("正在读取…", "Loading…")
                ) : activity.last_at ? (
                  <>
                    {t("最近一次", "Last request")} <span className="text-ash-900">{ago(activity.last_at, t)}</span>
                    {activity.last_model && <span className="font-mono text-[11px]"> · {activity.last_model}</span>}
                  </>
                ) : (
                  t("这段时间还没有调用。", "No requests in this period.")
                )}
              </p>
            </section>
          </div>
        )}
      </main>

      <footer className="flex h-[52px] shrink-0 items-center gap-1.5 border-t border-line-light bg-ash-100 px-4">
        {tools.length ? (
          <>
            <span className="mr-auto shrink-0 text-xs text-ash-600">{t(`已接入 ${tools.length} 个工具`, tools.length === 1 ? "1 tool connected" : `${tools.length} tools connected`)}</span>
            {shown.map((tool) => (
              <span key={tool.id} title={`${tool.name} · ${tool.applied!.key_name}${tool.applied!.conflict ? t(" · 配置已被外部修改", " · configuration changed elsewhere") : ""}`} className="relative">
                <ToolIcon tool={tool} small />
                {tool.applied!.conflict && <span className="absolute -right-0.5 -top-0.5 size-2 rounded-full border border-white bg-warning" />}
              </span>
            ))}
            {tools.length > shown.length && <span className="text-xs tabular-nums text-ash-500">+{tools.length - shown.length}</span>}
          </>
        ) : (
          <span className="text-xs text-ash-600">{t("还没有接入 AI 工具", "No AI tools connected yet")}</span>
        )}
      </footer>
    </div>
  );
}
