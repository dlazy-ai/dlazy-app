import { ArrowUpRight, RefreshCw } from "lucide-react";
import { useMemo, useState } from "react";
import { AGENT } from "./api";
import { reloadChats, useChats } from "./chats";
import { useT } from "./i18n";
import { CARD, Empty, Figures, Loading, PageHead, Problem, compact, folder, stamp } from "./kit";
import { Button, IconButton, Segmented, cx } from "./ui";

type Range = "today" | "7" | "30" | "all";
type By = "tool" | "model" | "project";
type Sum = { input: number; output: number; cache_read: number; cache_write: number; requests: number };
type Row = Sum & { time: number; tool: string; model: string; project: string; path: string; child: boolean };
type Bucket = Sum & { key: string; label: string };

const HOUR = 3_600_000;
const zero = (): Sum => ({ input: 0, output: 0, cache_read: 0, cache_write: 0, requests: 0 });
const total = (sum: Sum) => sum.input + sum.output + sum.cache_read + sum.cache_write;
function add(sum: Sum, row: Sum) {
  sum.input += row.input;
  sum.output += row.output;
  sum.cache_read += row.cache_read;
  sum.cache_write += row.cache_write;
  sum.requests += row.requests;
}
function midnight(time: number, daysBack = 0) {
  const date = new Date(time);
  date.setHours(0, 0, 0, 0);
  date.setDate(date.getDate() - daysBack);
  return date;
}

/** The empty buckets a chart of the range is drawn from: hours of today, days, or months. */
function buckets(range: Range, first: number): { rows: Bucket[]; key: (time: number) => string } {
  const now = Date.now();
  if (range === "today") {
    return { rows: Array.from({ length: 24 }, (_, hour) => ({ ...zero(), key: String(hour), label: `${String(hour).padStart(2, "0")}:00` })), key: (time) => String(new Date(time).getHours()) };
  }
  const start = range === "all" ? midnight(first) : midnight(now, Number(range) - 1);
  const months = range === "all" && now - start.getTime() > 62 * 24 * HOUR;
  const size = months ? 7 : 10;
  const rows: Bucket[] = [];
  if (months) start.setDate(1);
  for (const date = start; date.getTime() <= now; months ? date.setMonth(date.getMonth() + 1) : date.setDate(date.getDate() + 1)) {
    const key = stamp(date.getTime()).slice(0, size);
    rows.push({ ...zero(), key, label: months ? key : key.slice(5) });
  }
  return { rows, key: (time) => stamp(time).slice(0, size) };
}

/** Tokens the coding tools on this computer used, as their own conversation files record them. */
export function Usage({ page }: { page: (id: string) => void }) {
  const t = useT();
  const { chats, error, loading } = useChats();
  const [range, setRange] = useState<Range>("7");
  const [by, setBy] = useState<By>("tool");
  const [focus, setFocus] = useState<number>();

  const all = useMemo(() => {
    const rows: Row[] = [];
    for (const chat of chats ?? []) for (const slice of chat.usage) rows.push({ ...slice, time: slice.hour * HOUR, tool: chat.tool, model: slice.model || chat.model, project: chat.project, path: chat.path, child: chat.child });
    return rows;
  }, [chats]);

  const view = useMemo(() => {
    const now = Date.now();
    const from = range === "all" ? 0 : midnight(now, range === "today" ? 0 : Number(range) - 1).getTime();
    const rows = all.filter((row) => row.time >= from);
    const sum = zero();
    const chart = buckets(range, rows.reduce((first, row) => Math.min(first, row.time), now));
    const index = new Map(chart.rows.map((bucket) => [bucket.key, bucket]));
    const groups: Record<By, Map<string, Sum>> = { tool: new Map(), model: new Map(), project: new Map() };
    const sessions = new Set<string>();
    const projects = new Set<string>();
    for (const row of rows) {
      add(sum, row);
      const bucket = index.get(chart.key(row.time));
      if (bucket) add(bucket, row);
      for (const kind of ["tool", "model", "project"] as const) {
        const group = groups[kind];
        if (!group.has(row[kind])) group.set(row[kind], zero());
        add(group.get(row[kind])!, row);
      }
      if (!row.child) sessions.add(row.path);
      projects.add(row.project);
    }
    return { sum, chart: chart.rows, groups, sessions: sessions.size, projects: projects.size };
  }, [all, range]);

  const peak = Math.max(1, ...view.chart.map(total));
  const breakdown = [...view.groups[by]].sort((a, b) => total(b[1]) - total(a[1]));
  const top = breakdown.slice(0, 12);
  const rest = breakdown.slice(12);
  if (rest.length) {
    const other = zero();
    for (const [, sum] of rest) add(other, sum);
    top.push(["\u0000", other]);
  }
  const everything = Math.max(1, total(view.sum));
  const shownBucket = focus === undefined ? undefined : view.chart[focus];
  const title = (key: string) => (key === "\u0000" ? t(`其他 ${rest.length} 项`, `${rest.length} others`) : by === "tool" ? (AGENT[key] ?? key) : by === "project" ? (key ? folder(key) : t("未知项目", "Unknown project")) : key || t("未知模型", "Unknown model"));
  const marks = view.chart.length <= 8 ? view.chart.map((_, at) => at) : [0, Math.floor((view.chart.length - 1) / 2), view.chart.length - 1];

  return (
    <>
      <PageHead eyebrow="Usage" title={t("本机", "Token")} accent={t("用量", "usage")} text={t("把各个工具留在本机的会话记录加起来：用了多少 token、用在哪个工具、哪个模型、哪个项目上。", "The conversation files on this computer, added up: how many tokens were used, and on which tool, model and project.")}>
        <Figures
          rows={[
            [t("会话", "Sessions"), chats ? view.sessions : "–"],
            [t("项目", "Projects"), chats ? view.projects : "–"],
          ]}
        />
      </PageHead>

      <div className="mb-3 flex items-center justify-between gap-3">
        <Segmented
          small
          label={t("时间范围", "Time range")}
          value={range}
          onChange={(next) => {
            setRange(next);
            setFocus(undefined);
          }}
          options={[
            { value: "today", label: t("今天", "Today") },
            { value: "7", label: t("7 天", "7 days") },
            { value: "30", label: t("30 天", "30 days") },
            { value: "all", label: t("全部", "All time") },
          ]}
        />
        <div className="flex items-center gap-1">
          <Button variant="ghost" icon={<ArrowUpRight aria-hidden="true" />} onClick={() => page("manage")}>
            {t("网页控制台", "Web console")}
          </Button>
          <IconButton label={t("重新统计", "Add it up again")} loading={loading} onClick={() => void reloadChats()}>
            <RefreshCw aria-hidden="true" />
          </IconButton>
        </div>
      </div>

      {error && (
        <div className="mb-3">
          <Problem>{t.say(error)}</Problem>
        </div>
      )}

      {!chats ? (
        !error && <Loading label={t("正在统计本机用量", "Adding up the usage on this computer")} rows={3} />
      ) : (
        <div className="animate-fade-up space-y-4">
          <dl className="grid grid-cols-6 gap-3 max-[900px]:grid-cols-3">
            {(
              [
                [t("总 Tokens", "Total tokens"), total(view.sum)],
                [t("输入", "Input"), view.sum.input],
                [t("输出", "Output"), view.sum.output],
                [t("缓存读取", "Cache read"), view.sum.cache_read],
                [t("缓存写入", "Cache write"), view.sum.cache_write],
                [t("请求数", "Requests"), view.sum.requests],
              ] as const
            ).map(([label, value], at) => (
              <div key={label} className={cx(CARD, "px-4 py-3.5")}>
                <dt className="text-xs text-ash-500">{label}</dt>
                <dd className={cx("mt-1 font-display text-[22px] font-bold tabular-nums leading-tight", at === 0 && "text-primary-strong")} title={value.toLocaleString("en-US")}>
                  {compact(value)}
                </dd>
              </div>
            ))}
          </dl>

          {!total(view.sum) ? (
            <Empty>{all.length ? t("这段时间里没有用量记录，换个时间范围看看。", "Nothing was used in this period. Try another range.") : t("本机的会话记录里还没有 token 统计。用 Claude Code、Codex 或 Gemini CLI 聊几句再回来。", "The conversations on this computer carry no token counts yet. Use Claude Code, Codex or Gemini CLI for a while, then come back.")}</Empty>
          ) : (
            <>
              <section className={cx(CARD, "px-5 py-4")}>
                <div className="mb-3 flex items-center justify-between gap-4">
                  <h2 className="font-display text-[15px] font-semibold">{range === "today" ? t("今天每小时", "Today by the hour") : view.chart[0]?.key.length === 7 ? t("每月用量", "By month") : t("每日用量", "By day")}</h2>
                  <p className="min-w-0 truncate text-xs tabular-nums text-ash-600" aria-live="polite">
                    {shownBucket ? (
                      `${shownBucket.label} · ${t("输入", "in")} ${compact(shownBucket.input)} · ${t("输出", "out")} ${compact(shownBucket.output)} · ${t("缓存", "cache")} ${compact(shownBucket.cache_read + shownBucket.cache_write)} · ${t(`${shownBucket.requests} 次请求`, `${shownBucket.requests} requests`)}`
                    ) : (
                      <span className="flex items-center gap-3">
                        {(
                          [
                            ["bg-ash-900", t("输入", "Input")],
                            ["bg-primary", t("输出", "Output")],
                            ["bg-ash-400", t("缓存", "Cache")],
                          ] as const
                        ).map(([tone, label]) => (
                          <span key={label} className="flex items-center gap-1.5">
                            <span className={cx("size-2 rounded-sm", tone)} />
                            {label}
                          </span>
                        ))}
                      </span>
                    )}
                  </p>
                </div>
                <div className="flex gap-2">
                  <div className="flex h-44 w-10 shrink-0 flex-col justify-between text-right font-mono text-[10px] text-ash-500">
                    <span>{compact(peak)}</span>
                    <span>{compact(Math.round(peak / 2))}</span>
                    <span>0</span>
                  </div>
                  <div className="min-w-0 flex-1">
                    <svg className="h-44 w-full" role="img" aria-label={t("用量柱状图", "Usage bar chart")} onMouseLeave={() => setFocus(undefined)}>
                      {["0.5", "50%", "99.5%"].map((y) => (
                        <line key={y} x1="0" x2="100%" y1={y} y2={y} className="stroke-line-light" />
                      ))}
                      {view.chart.map((bucket, at) => {
                        const slot = 100 / view.chart.length;
                        const parts = [
                          [bucket.input, "fill-ash-900"],
                          [bucket.output, "fill-primary"],
                          [bucket.cache_read + bucket.cache_write, "fill-ash-400"],
                        ] as const;
                        let below = 0;
                        return (
                          <g key={bucket.key} onMouseEnter={() => setFocus(at)}>
                            <rect x={`${at * slot}%`} width={`${slot}%`} height="100%" className={focus === at ? "fill-black/[0.04]" : "fill-transparent"} />
                            {parts.map(([value, tone]) => {
                              const height = (value / peak) * 100;
                              below += height;
                              return height > 0 && <rect key={tone} x={`${(at + 0.18) * slot}%`} width={`${slot * 0.64}%`} y={`${100 - below}%`} height={`${height}%`} className={tone} />;
                            })}
                          </g>
                        );
                      })}
                    </svg>
                    <div className="mt-1.5 flex justify-between font-mono text-[10px] text-ash-500">
                      {marks.map((at) => (
                        <span key={at}>{view.chart[at]?.label}</span>
                      ))}
                    </div>
                  </div>
                </div>
              </section>

              <section className={CARD}>
                <div className="flex items-center justify-between gap-4 border-b border-line-light px-5 py-3">
                  <h2 className="font-display text-[15px] font-semibold">{t("用量分布", "Where it went")}</h2>
                  <Segmented
                    small
                    label={t("分组方式", "Group by")}
                    value={by}
                    onChange={setBy}
                    options={[
                      { value: "tool", label: t("工具", "Tool"), count: view.groups.tool.size },
                      { value: "model", label: t("模型", "Model"), count: view.groups.model.size },
                      { value: "project", label: t("项目", "Project"), count: view.groups.project.size },
                    ]}
                  />
                </div>
                <ul>
                  {top.map(([key, sum]) => {
                    const share = (total(sum) / everything) * 100;
                    return (
                      <li key={key} className="grid grid-cols-[minmax(0,1.3fr)_minmax(0,1fr)_88px_88px_52px] items-center gap-4 border-b border-line-light px-5 py-2.5 last:border-b-0">
                        <span className={cx("truncate text-sm font-medium", by === "model" && "font-mono text-[13px]")} title={by === "project" ? key : undefined}>
                          {title(key)}
                        </span>
                        <svg className="h-1.5 w-full" aria-hidden="true">
                          <rect width="100%" height="100%" rx="3" className="fill-ash-300" />
                          <rect width={`${Math.max(share, 1)}%`} height="100%" rx="3" className="fill-primary" />
                        </svg>
                        <span className="text-right text-[13px] tabular-nums" title={total(sum).toLocaleString("en-US")}>
                          {compact(total(sum))}
                        </span>
                        <span className="text-right text-xs tabular-nums text-ash-500">{t(`${compact(sum.requests)} 次请求`, `${compact(sum.requests)} req`)}</span>
                        <span className="text-right text-xs tabular-nums text-ash-500">{share < 0.1 ? "<0.1" : share.toFixed(1)}%</span>
                      </li>
                    );
                  })}
                </ul>
              </section>
            </>
          )}

          <p className="px-1 text-xs leading-5 text-ash-500">{t("数字来自 Claude Code、Codex 和 Gemini CLI 写在本机会话文件里的 token 计数，只在本机统计。这里不计算费用，账单以网页控制台为准。", "The figures are the token counts Claude Code, Codex and Gemini CLI write into their conversation files, added up on this computer only. Costs are not worked out here; the web console has the bill.")}</p>
        </div>
      )}
    </>
  );
}
