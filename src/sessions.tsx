import { FileDown, RefreshCw, SquareTerminal, Trash2, Undo2 } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { AGENT, rpc, type Chat, type Hit, type Transcript, type Trashed } from "./api";
import { ToolIcon } from "./brand";
import { resumeCommand } from "./catalog";
import { reloadChats, useChats } from "./chats";
import { useT } from "./i18n";
import { CARD, Command, Confirm, Empty, Figures, Loading, PageHead, Problem, SearchBox, ago, bytes, compact, folder, stamp, useCopy, type Host } from "./kit";
import { Button, Chip, Dialog, IconButton, Segmented, Select, cx } from "./ui";

type Scope = "title" | "content";

const PAGE = 100;
const name = (tool: string) => AGENT[tool] ?? tool;
const icon = (tool: string) => ({ id: tool, name: name(tool) });
const tokens = (chat: Chat) => chat.usage.reduce((sum, slice) => sum + slice.input + slice.output + slice.cache_read + slice.cache_write, 0);

/** The conversations the coding tools keep on this computer: find one, read it, pick it up again. */
export function Sessions({ host }: { host: Host }) {
  const t = useT();
  const { chats, error, loading } = useChats();
  const [tool, setTool] = useState("all");
  const [project, setProject] = useState("*");
  const [scope, setScope] = useState<Scope>("title");
  const [search, setSearch] = useState("");
  const [hits, setHits] = useState<Map<string, Hit>>();
  const [searching, setSearching] = useState(false);
  const [limit, setLimit] = useState(PAGE);
  const [open, setOpen] = useState<Chat>();
  const [trash, setTrash] = useState(false);
  const [busy, setBusy] = useState("");

  const needle = search.trim();
  const deep = scope === "content" && needle.length >= 2;

  useEffect(() => {
    if (!deep) {
      setHits(undefined);
      setSearching(false);
      return;
    }
    let live = true;
    setSearching(true);
    const timer = setTimeout(() => {
      rpc<Hit[] | null>("search_sessions", { query: needle })
        .then((found) => {
          // Nothing comes back from a search a newer one has overtaken.
          if (!live || !found) return;
          setHits(new Map(found.map((hit) => [hit.path, hit])));
          setSearching(false);
        })
        .catch((reason) => {
          if (!live) return;
          setSearching(false);
          host.report(reason);
        });
    }, 300);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [deep, needle]);

  useEffect(() => setLimit(PAGE), [tool, project, scope, needle]);

  // Helper agents write files of their own; they belong to the conversation that started them.
  const all = useMemo(() => (chats ?? []).filter((chat) => !chat.child).sort((a, b) => b.updated - a.updated), [chats]);
  const counts = useMemo(() => {
    const count: Record<string, number> = {};
    for (const chat of all) count[chat.tool] = (count[chat.tool] ?? 0) + 1;
    return count;
  }, [all]);
  const ofTool = tool === "all" ? all : all.filter((chat) => chat.tool === tool);
  const projects = useMemo(() => {
    const count = new Map<string, number>();
    for (const chat of ofTool) count.set(chat.project, (count.get(chat.project) ?? 0) + 1);
    return [...count].sort((a, b) => b[1] - a[1]);
  }, [chats, tool]);
  const lower = needle.toLowerCase();
  const matched = ofTool.filter((chat) => {
    if (project !== "*" && (chat.project || "-") !== project) return false;
    if (!needle) return true;
    if (scope === "content") return deep && !!hits?.has(chat.path);
    return `${chat.title} ${chat.project} ${chat.id}`.toLowerCase().includes(lower);
  });
  const groups = useMemo(() => {
    const grouped = new Map<string, Chat[]>();
    for (const chat of matched.slice(0, limit)) grouped.set(chat.project, [...(grouped.get(chat.project) ?? []), chat]);
    return [...grouped];
  }, [matched, limit]);

  async function resume(chat: Chat) {
    setBusy(`resume:${chat.path}`);
    try {
      await rpc("resume_session", { tool: chat.tool, path: chat.path });
      host.notify(t("已在终端里继续这个会话。", "The conversation continues in a terminal."));
    } catch (reason) {
      host.report(reason);
    } finally {
      setBusy("");
    }
  }

  const unknown = t("未知项目", "Unknown project");

  return (
    <>
      <PageHead eyebrow="Sessions" title={t("本机的", "Conversations on")} accent={t("会话", "this computer")} text={t("Claude Code、Codex 和 Gemini CLI 留在本机的会话都在这里：按项目找、搜聊天内容、回到终端接着聊。", "Everything Claude Code, Codex and Gemini CLI keep on this computer: browse by project, search what was said, and carry on in a terminal.")}>
        <Figures
          rows={[
            [t("会话", "Sessions"), chats ? all.length : "–"],
            [t("项目", "Projects"), chats ? new Set(all.map((chat) => chat.project)).size : "–"],
          ]}
        />
      </PageHead>

      <div className="mb-3 flex items-center justify-between gap-3">
        <Segmented
          small
          label={t("按工具筛选", "Filter by tool")}
          value={tool}
          onChange={(next) => {
            setTool(next);
            setProject("*");
          }}
          options={[{ value: "all", label: t("全部", "All"), count: all.length }, ...["claude", "codex", "gemini"].map((id) => ({ value: id, label: name(id), count: counts[id] ?? 0 }))]}
        />
        <div className="flex items-center gap-1">
          <Button variant="ghost" icon={<Trash2 aria-hidden="true" />} onClick={() => setTrash(true)}>
            {t("回收站", "Trash")}
          </Button>
          <IconButton label={t("重新读取会话", "Read the conversations again")} loading={loading} onClick={() => void reloadChats()}>
            <RefreshCw aria-hidden="true" />
          </IconButton>
        </div>
      </div>
      <div className="mb-3 flex items-center justify-between gap-3">
        <div className="w-56 min-w-0">
          <Select small search label={t("项目", "Project")} value={project} options={[{ value: "*", label: t("全部项目", "All projects"), hint: String(ofTool.length) }, ...projects.map(([path, count]) => ({ value: path || "-", label: path ? folder(path) : unknown, hint: String(count) }))]} onChange={setProject} />
        </div>
        <div className="flex items-center gap-2">
          <Segmented
            small
            label={t("搜索范围", "Search in")}
            value={scope}
            onChange={setScope}
            options={[
              { value: "title", label: t("标题与路径", "Titles & paths") },
              { value: "content", label: t("聊天内容", "Messages") },
            ]}
          />
          <SearchBox wide label={scope === "content" ? t("搜索聊天内容", "Search messages") : t("搜索会话", "Search sessions")} value={search} onChange={setSearch} />
        </div>
      </div>

      {error && (
        <div className="mb-3">
          <Problem>{t.say(error)}</Problem>
        </div>
      )}

      {!chats ? (
        !error && <Loading label={t("正在读取本机会话", "Reading the conversations on this computer")} rows={5} />
      ) : scope === "content" && needle && !deep ? (
        <Empty>{t("再输入一个字开始搜索聊天内容。", "Type one more character to search the messages.")}</Empty>
      ) : deep && searching && !hits ? (
        <Loading label={t("正在搜索聊天内容", "Searching the messages")} rows={3} />
      ) : !matched.length ? (
        <Empty>{needle ? t(`没有找到“${needle}”。`, `Nothing found for "${needle}".`) : all.length ? t("这个筛选下没有会话。", "No conversations match this filter.") : t("本机还没有 Claude Code、Codex 或 Gemini CLI 的会话记录。", "There are no Claude Code, Codex or Gemini CLI conversations on this computer yet.")}</Empty>
      ) : (
        <div className={cx(searching && "opacity-60")}>
          {groups.map(([path, rows]) => (
            <section key={path} className="mb-5 animate-fade-up">
              <h2 className="mb-2 flex items-baseline gap-2 px-1">
                <span className="shrink-0 font-display text-sm font-semibold">{path ? folder(path) : unknown}</span>
                <span className="selectable min-w-0 flex-1 truncate font-mono text-[11px] text-ash-500" title={path}>
                  {path}
                </span>
                <span className="shrink-0 text-xs tabular-nums text-ash-500">{rows.length}</span>
              </h2>
              <ul className={CARD}>
                {rows.map((chat) => {
                  const hit = deep ? hits?.get(chat.path) : undefined;
                  const used = tokens(chat);
                  return (
                    <li key={chat.path} className="flex items-center gap-2 border-b border-line-light pr-4 transition-colors last:border-b-0 hover:bg-black/[0.02]">
                      <button type="button" onClick={() => setOpen(chat)} className="flex min-w-0 flex-1 items-center gap-3.5 py-3 pl-5 text-left focus-visible:bg-black/[0.03] focus-visible:outline-none">
                        <ToolIcon tool={icon(chat.tool)} small />
                        <span className="min-w-0 flex-1">
                          <span className="block truncate text-sm font-medium">{chat.title || t("未命名会话", "Untitled conversation")}</span>
                          {hit ? (
                            <span className="mt-0.5 block truncate text-xs text-ash-600">
                              …{hit.before}
                              <mark className="rounded bg-primary/20 px-0.5 text-ash-900">{hit.found}</mark>
                              {hit.after}…
                            </span>
                          ) : (
                            <span className="mt-0.5 block truncate text-xs text-ash-500">{[name(chat.tool), t(`${chat.messages} 条消息`, `${chat.messages} messages`), chat.model, used > 0 && `${compact(used)} tokens`, ago(chat.updated, t)].filter(Boolean).join(" · ")}</span>
                          )}
                        </span>
                      </button>
                      <Button variant="ghost" icon={<SquareTerminal aria-hidden="true" />} loading={busy === `resume:${chat.path}`} disabled={!!busy} onClick={() => void resume(chat)}>
                        {t("在终端继续", "Continue")}
                      </Button>
                    </li>
                  );
                })}
              </ul>
            </section>
          ))}
          {matched.length > limit && (
            <div className="flex justify-center">
              <Button onClick={() => setLimit(limit + PAGE)}>{t(`显示更多（还有 ${matched.length - limit} 个）`, `Show more (${matched.length - limit} left)`)}</Button>
            </div>
          )}
          <p className="mt-4 px-1 text-xs leading-5 text-ash-500">{t("会话只在本机读取，不会上传。暂不包含 OpenCode 等其他工具的会话。", "Conversations are read on this computer only and never uploaded. Other tools, such as OpenCode, are not covered yet.")}</p>
        </div>
      )}

      {open && <ChatDialog chat={open} host={host} resume={() => void resume(open)} resuming={busy === `resume:${open.path}`} close={() => setOpen(undefined)} />}
      {trash && <TrashDialog host={host} close={() => setTrash(false)} />}
    </>
  );
}

function ChatDialog({ chat, host, resume, resuming, close }: { chat: Chat; host: Host; resume: () => void; resuming: boolean; close: () => void }) {
  const t = useT();
  const [transcript, setTranscript] = useState<Transcript>();
  const [failure, setFailure] = useState("");
  const [busy, setBusy] = useState("");
  const [copied, copy] = useCopy();
  const command = resumeCommand(chat.tool, chat.id);

  useEffect(() => {
    let live = true;
    rpc<Transcript>("session_messages", { tool: chat.tool, path: chat.path })
      .then((result) => live && setTranscript(result))
      .catch((reason) => live && setFailure(t.say(String(reason))));
    return () => {
      live = false;
    };
  }, [chat.path]);

  async function run(label: string, action: () => Promise<void>) {
    setBusy(label);
    try {
      await action();
    } catch (reason) {
      host.report(reason);
    } finally {
      setBusy("");
    }
  }
  const remove = () =>
    run("trash", async () => {
      await rpc("trash_session", { tool: chat.tool, path: chat.path });
      host.notify(t("会话已移到回收站，可以随时恢复。", "The conversation is in the trash and can be restored at any time."));
      close();
      void reloadChats();
    });
  const save = () =>
    run("export", async () => {
      const file = await rpc<string>("export_session", { tool: chat.tool, path: chat.path, english: t.english });
      host.notify(t(`已导出到下载文件夹：${folder(file)}`, `Saved to Downloads: ${folder(file)}`));
      await rpc("open_downloads").catch(() => {});
    });

  return (
    <Dialog
      wide
      title={(chat.title || t("未命名会话", "Untitled conversation")).slice(0, 80)}
      lead={<ToolIcon tool={icon(chat.tool)} />}
      close={() => !busy && close()}
      footer={
        <>
          <div className="mr-auto">
            <Button size="md" variant="ghost" icon={<Trash2 aria-hidden="true" />} loading={busy === "trash"} disabled={!!busy} onClick={() => void remove()}>
              {t("移至回收站", "Move to trash")}
            </Button>
          </div>
          <Button size="md" icon={<FileDown aria-hidden="true" />} loading={busy === "export"} disabled={!!busy} onClick={() => void save()}>
            {t("导出 Markdown", "Export Markdown")}
          </Button>
          <Button size="md" variant="primary" icon={<SquareTerminal aria-hidden="true" />} loading={resuming} disabled={!!busy} onClick={resume}>
            {t("在终端继续", "Continue in terminal")}
          </Button>
        </>
      }
    >
      <div className="space-y-3">
        <p className="selectable text-xs leading-5 text-ash-500">{[name(chat.tool), chat.project, chat.model, t(`${chat.messages} 条消息`, `${chat.messages} messages`), bytes(chat.size), stamp(chat.updated)].filter(Boolean).join(" · ")}</p>
        {command && <Command value={command} copied={copied === "resume"} copy={() => copy("resume", command)} />}
        {failure ? (
          <Problem>{failure}</Problem>
        ) : !transcript ? (
          <p className="py-10 text-center text-[13px] text-ash-500">{t("正在读取聊天记录…", "Reading the conversation…")}</p>
        ) : !transcript.messages.length ? (
          <p className="py-10 text-center text-[13px] text-ash-500">{t("这个会话里没有可以显示的消息。", "This conversation has no messages to show.")}</p>
        ) : (
          <ol className="scrollbar-thin max-h-[46vh] space-y-2 overflow-y-auto rounded-xl border border-line-light bg-ash-100 p-3">
            {transcript.truncated && <li className="px-1 text-xs text-ash-500">{t("会话很长，这里只显示最近的一部分。导出 Markdown 可以看到更多。", "This is a long conversation; only the latest part is shown. Export it to read more.")}</li>}
            {transcript.messages.map((message, index) => (
              <li key={index} className={cx("rounded-lg border px-3 py-2", message.role === "user" ? "border-primary/20 bg-primary/[0.04]" : "border-line-light bg-white")}>
                <p className="mb-1 flex items-center gap-2 text-[11px] font-medium uppercase tracking-wider text-ash-500">
                  {message.role === "user" ? t("你", "You") : name(chat.tool)}
                  {message.time > 0 && <span className="font-normal normal-case tracking-normal">{stamp(message.time)}</span>}
                </p>
                {message.text && <p className="selectable whitespace-pre-wrap break-words text-[13px] leading-6 text-ash-900">{message.text}</p>}
                {message.tools.length > 0 && (
                  <p className="mt-1.5 flex flex-wrap gap-1">
                    {message.tools.map((tool, at) => (
                      <Chip key={at}>{tool}</Chip>
                    ))}
                  </p>
                )}
              </li>
            ))}
          </ol>
        )}
      </div>
    </Dialog>
  );
}

function TrashDialog({ host, close }: { host: Host; close: () => void }) {
  const t = useT();
  const [rows, setRows] = useState<Trashed[]>();
  const [busy, setBusy] = useState("");

  const load = () =>
    rpc<Trashed[]>("list_trash")
      .then(setRows)
      .catch((reason) => {
        setRows((current) => current ?? []);
        host.report(reason);
      });
  useEffect(() => void load(), []);

  async function run(label: string, action: () => Promise<unknown>, done: string) {
    setBusy(label);
    try {
      await action();
      host.notify(done);
    } catch (reason) {
      host.report(reason);
    } finally {
      await load();
      setBusy("");
    }
  }

  return (
    <Dialog
      wide
      title={t("会话回收站", "Conversation trash")}
      close={() => !busy && close()}
      footer={
        <>
          <div className="mr-auto">
            <Confirm label={t("清空回收站", "Empty the trash")} sure={t("确认全部彻底删除", "Yes, delete them all for good")} busy={busy === "purge"} disabled={!!busy || !rows?.length} icon={<Trash2 aria-hidden="true" />} onConfirm={() => void run("purge", () => rpc("purge_trash", { key: null }), t("回收站已清空。", "The trash is empty."))} />
          </div>
          <Button size="md" variant="primary" disabled={!!busy} onClick={close}>
            {t("完成", "Done")}
          </Button>
        </>
      }
    >
      <p className="mb-3 text-sm leading-6 text-ash-600">{t("移到这里的会话不会出现在工具里。恢复会放回原来的位置；彻底删除后无法找回。", "Conversations here no longer show up in their tool. Restoring puts one back where it was; deleting for good cannot be undone.")}</p>
      {!rows ? (
        <p className="py-10 text-center text-[13px] text-ash-500">{t("正在读取…", "Reading…")}</p>
      ) : !rows.length ? (
        <p className="rounded-xl border border-dashed border-line-strong px-4 py-10 text-center text-[13px] text-ash-600">{t("回收站是空的。", "The trash is empty.")}</p>
      ) : (
        <ul className="scrollbar-thin max-h-[46vh] overflow-y-auto rounded-xl border border-line-light">
          {rows.map((row) => (
            <li key={row.key} className="flex items-center gap-3 border-b border-line-light px-3 py-2.5 last:border-b-0">
              <ToolIcon tool={icon(row.tool)} small />
              <div className="min-w-0 flex-1">
                <p className="truncate text-sm font-medium">{row.title || t("未命名会话", "Untitled conversation")}</p>
                <p className="truncate text-xs text-ash-500">{[row.project && folder(row.project), bytes(row.size), t(`${ago(row.deleted, t)}删除`, `deleted ${ago(row.deleted, t)}`)].filter(Boolean).join(" · ")}</p>
              </div>
              <Button
                variant="ghost"
                icon={<Undo2 aria-hidden="true" />}
                loading={busy === `restore:${row.key}`}
                disabled={!!busy}
                onClick={() =>
                  void run(
                    `restore:${row.key}`,
                    async () => {
                      await rpc("restore_trash", { key: row.key });
                      void reloadChats();
                    },
                    t("会话已恢复到原来的位置。", "The conversation is back where it was."),
                  )
                }
              >
                {t("恢复", "Restore")}
              </Button>
              <Confirm label={t("彻底删除", "Delete")} sure={t("确认删除", "Confirm")} busy={busy === `purge:${row.key}`} disabled={!!busy} onConfirm={() => void run(`purge:${row.key}`, () => rpc("purge_trash", { key: row.key }), t("会话已彻底删除。", "The conversation was deleted for good."))} />
            </li>
          ))}
        </ul>
      )}
    </Dialog>
  );
}
