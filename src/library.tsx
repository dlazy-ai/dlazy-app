import { Download, FilePlus2, Pencil, Plus, RefreshCw, Send, Trash2 } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { AGENT, rpc, type Mcp, type Prompt, type Prompts, type Server, type Skill, type Skills, type Spec, type Target } from "./api";
import { ToolIcon } from "./brand";
import { useT } from "./i18n";
import { AREA, CARD, Confirm, Empty, Field, Figures, INPUT, Loading, PageHead, Problem, ROW, Tick, ago, type Host } from "./kit";
import { TEMPLATES } from "./templates";
import { Button, Chip, Dialog, IconButton, Segmented, Select, cx } from "./ui";

type Tab = "prompts" | "mcp" | "skills";

/** Column titles short enough for a narrow table. */
const SHORT: Record<string, string> = { claude: "Claude", codex: "Codex", gemini: "Gemini", opencode: "OpenCode", agents: ".agents" };

/** Reads one part of the library, and reads it again when asked. */
function useRead<T>(command: string) {
  const [data, setData] = useState<T>();
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(true);
  const reload = useCallback(async () => {
    setLoading(true);
    try {
      setData(await rpc<T>(command));
      setError("");
    } catch (failure) {
      setError(String(failure));
    } finally {
      setLoading(false);
    }
  }, [command]);
  useEffect(() => void reload(), [reload]);
  return { data, error, loading, reload };
}

/** Runs one change at a time, says how it went, and reads the list again afterwards. */
function useAct(host: Host, reload: () => Promise<void>) {
  const [busy, setBusy] = useState("");
  async function act(label: string, action: () => Promise<unknown>, done?: string) {
    if (busy) return false;
    setBusy(label);
    try {
      await action();
      if (done) host.notify(done);
      return true;
    } catch (error) {
      host.report(error);
      return false;
    } finally {
      await reload();
      setBusy("");
    }
  }
  return [busy, act] as const;
}

/** Instructions, MCP servers and skills kept once and handed to every coding tool. */
export function Library({ host }: { host: Host }) {
  const t = useT();
  const [tab, setTab] = useState<Tab>("prompts");
  const [counts, setCounts] = useState<Partial<Record<Tab, number>>>({});
  const count = useCallback((kind: Tab, value: number) => setCounts((current) => (current[kind] === value ? current : { ...current, [kind]: value })), []);

  // The page opens on one tab; the other two are counted quietly so the figures are whole from the start.
  useEffect(() => {
    void rpc<Mcp>("library_mcp")
      .then((mcp) => count("mcp", mcp.servers.length))
      .catch(() => {});
    void rpc<Skills>("library_skills")
      .then((skills) => count("skills", skills.skills.filter((skill) => skill.stored).length))
      .catch(() => {});
  }, [count]);

  return (
    <>
      <PageHead eyebrow="Library" title={t("一处保存，", "Keep it once,")} accent={t("处处可用", "use it everywhere")} text={t("把常用的指令、MCP 服务和技能存在这里，再勾选要用它们的工具。换一个工具，不用再配一遍。", "Keep the instructions, MCP servers and skills you rely on here, then tick the tools that should use them. A new tool needs no second setup.")}>
        <Figures
          rows={[
            [t("指令", "Instructions"), counts.prompts ?? "–"],
            ["MCP", counts.mcp ?? "–"],
            [t("技能", "Skills"), counts.skills ?? "–"],
          ]}
        />
      </PageHead>

      <div className="mb-4">
        <Segmented
          label={t("资源类型", "Kind of resource")}
          value={tab}
          onChange={setTab}
          options={[
            { value: "prompts", label: t("指令", "Instructions") },
            { value: "mcp", label: t("MCP 服务", "MCP servers") },
            { value: "skills", label: t("技能", "Skills") },
          ]}
        />
      </div>

      {tab === "prompts" ? <PromptsTab host={host} count={count} /> : tab === "mcp" ? <McpTab host={host} count={count} /> : <SkillsTab host={host} count={count} />}
    </>
  );
}

type TabProps = { host: Host; count: (kind: Tab, value: number) => void };

// ───────────────────────────── Instructions ─────────────────────────────

type PromptOpen = { kind: "edit"; prompt?: Prompt; name?: string; content?: string } | { kind: "write"; prompt: Prompt } | { kind: "file"; target: Target };

function PromptsTab({ host, count }: TabProps) {
  const t = useT();
  const { data, error, loading, reload } = useRead<Prompts>("library_prompts");
  const [busy, act] = useAct(host, reload);
  const [open, setOpen] = useState<PromptOpen>();
  useEffect(() => {
    if (data) count("prompts", data.prompts.length);
  }, [data, count]);

  if (!data) return error ? <Problem>{t.say(error)}</Problem> : <Loading label={t("正在读取指令", "Reading the instructions")} rows={3} />;
  const close = () => setOpen(undefined);

  return (
    <div className="animate-fade-up space-y-6">
      {error && <Problem>{t.say(error)}</Problem>}

      <section>
        <div className="mb-2 flex items-center justify-between gap-3 px-1">
          <h2 className="label">
            {t("我的指令", "My instructions")} · {data.prompts.length}
          </h2>
          <div className="flex items-center gap-1">
            <IconButton label={t("重新读取", "Read again")} loading={loading} onClick={() => void reload()}>
              <RefreshCw aria-hidden="true" />
            </IconButton>
            <Button variant="primary" icon={<Plus aria-hidden="true" />} onClick={() => setOpen({ kind: "edit" })}>
              {t("新建指令", "New instruction")}
            </Button>
          </div>
        </div>
        {!data.prompts.length ? (
          <Empty>{t("还没有保存的指令。新建一条，或从模板开始，再写入 Claude Code、Codex、Gemini CLI 或 OpenCode。", "No instructions saved yet. Write one or start from a template, then put it into Claude Code, Codex, Gemini CLI or OpenCode.")}</Empty>
        ) : (
          <ul className={CARD}>
            {data.prompts.map((prompt) => (
              <li key={prompt.id} className={ROW}>
                <div className="min-w-0 flex-1">
                  <h3 className="truncate font-display text-[15px] font-semibold">{prompt.name}</h3>
                  <p className="mt-0.5 truncate text-xs text-ash-500">
                    {t(`${prompt.content.length} 字`, `${prompt.content.length} characters`)} · {ago(prompt.updated, t)} · {prompt.content.replace(/^#+\s*/, "").split("\n")[0]}
                  </p>
                </div>
                <div className="flex shrink-0 items-center gap-1">
                  <Button icon={<Send aria-hidden="true" />} disabled={!!busy} onClick={() => setOpen({ kind: "write", prompt })}>
                    {t("写入工具", "Put into tools")}
                  </Button>
                  <IconButton label={t(`编辑 ${prompt.name}`, `Edit ${prompt.name}`)} disabled={!!busy} onClick={() => setOpen({ kind: "edit", prompt })}>
                    <Pencil aria-hidden="true" />
                  </IconButton>
                  <Confirm label={t("删除", "Delete")} sure={t("确认删除", "Really delete")} busy={busy === `delete:${prompt.id}`} disabled={!!busy} icon={<Trash2 aria-hidden="true" />} onConfirm={() => void act(`delete:${prompt.id}`, () => rpc("delete_prompt", { id: prompt.id }), t("已删除这条指令", "The instruction was deleted"))} />
                </div>
              </li>
            ))}
          </ul>
        )}
      </section>

      <section>
        <h2 className="label mb-2 px-1">{t("各工具当前的指令文件", "What each tool reads now")}</h2>
        <ul className={CARD}>
          {data.targets.map((target) => {
            const filled = target.exists && !!target.content.trim();
            return (
              <li key={target.tool} className={ROW}>
                <ToolIcon tool={{ id: target.tool, name: AGENT[target.tool] ?? target.tool }} />
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2">
                    <h3 className="truncate font-display text-[15px] font-semibold">{AGENT[target.tool] ?? target.tool}</h3>
                    {filled ? <Chip tone="success">{t(`${target.content.length} 字`, `${target.content.length} characters`)}</Chip> : <Chip>{t("还没有内容", "Empty")}</Chip>}
                  </div>
                  <p className="selectable mt-0.5 truncate font-mono text-xs text-ash-500" title={target.path}>
                    {target.path}
                  </p>
                </div>
                <div className="flex shrink-0 items-center gap-1">
                  {filled && (
                    <Button variant="ghost" icon={<FilePlus2 aria-hidden="true" />} disabled={!!busy} onClick={() => setOpen({ kind: "edit", name: t(`${AGENT[target.tool]} 的指令`, `${AGENT[target.tool]} instructions`), content: target.content })}>
                      {t("存入资源库", "Keep in library")}
                    </Button>
                  )}
                  <Button icon={<Pencil aria-hidden="true" />} disabled={!!busy} onClick={() => setOpen({ kind: "file", target })}>
                    {filled ? t("查看与编辑", "View and edit") : t("直接编写", "Write it")}
                  </Button>
                </div>
              </li>
            );
          })}
        </ul>
        <p className="mt-3 px-1 text-xs leading-5 text-ash-500">{t("指令文件对这个工具的所有项目生效。每次改写之前，dlazy 都会把原来的内容备份到自己的资料夹里。", "An instruction file applies to every project of its tool. Before each rewrite dlazy keeps a copy of the old text in its own folder.")}</p>
      </section>

      {open?.kind === "edit" && (
        <PromptDialog
          prompt={open.prompt}
          name={open.name}
          content={open.content}
          busy={busy === "save"}
          close={close}
          save={async (name, content) => {
            if (await act("save", () => rpc("save_prompt", { id: open.prompt?.id ?? null, name, content }), t("指令已保存", "The instruction was saved"))) close();
          }}
        />
      )}
      {open?.kind === "write" && (
        <WriteDialog
          prompt={open.prompt}
          targets={data.targets}
          busy={busy === "write"}
          close={close}
          write={async (tools) => {
            const done = await act(
              "write",
              async () => {
                for (const tool of tools) await rpc("write_instruction", { tool, content: open.prompt.content });
              },
              t(`已写入 ${tools.length} 个工具`, `Written into ${tools.length} ${tools.length === 1 ? "tool" : "tools"}`),
            );
            if (done) close();
          }}
        />
      )}
      {open?.kind === "file" && (
        <FileDialog
          target={open.target}
          busy={busy === "file"}
          close={close}
          save={async (content) => {
            if (await act("file", () => rpc("write_instruction", { tool: open.target.tool, content }), content.trim() ? t("指令文件已更新", "The instruction file was updated") : t("指令文件已清空", "The instruction file was cleared"))) close();
          }}
        />
      )}
    </div>
  );
}

function PromptDialog({ prompt, name: firstName, content: firstContent, busy, close, save }: { prompt?: Prompt; name?: string; content?: string; busy: boolean; close: () => void; save: (name: string, content: string) => void }) {
  const t = useT();
  const [name, setName] = useState(prompt?.name ?? firstName ?? "");
  const [content, setContent] = useState(prompt?.content ?? firstContent ?? "");
  const [template, setTemplate] = useState("");
  const fresh = !prompt && firstContent === undefined;

  return (
    <Dialog
      wide
      title={prompt ? t("编辑指令", "Edit the instruction") : t("新建指令", "New instruction")}
      close={close}
      footer={
        <>
          <Button onClick={close}>{t("取消", "Cancel")}</Button>
          <Button variant="primary" loading={busy} disabled={!name.trim() || !content.trim()} onClick={() => save(name.trim(), content)}>
            {t("保存", "Save")}
          </Button>
        </>
      }
    >
      <div className="space-y-4">
        <div className={cx("grid gap-3", fresh && "grid-cols-2")}>
          <Field label={t("名称", "Name")}>
            <input name="name" aria-label={t("名称", "Name")} maxLength={80} value={name} onChange={(event) => setName(event.target.value)} placeholder={t("例如：我的编码习惯", "For example: how I like to code")} className={INPUT} />
          </Field>
          {fresh && (
            <Field label={t("从模板开始", "Start from a template")}>
              <Select
                label={t("模板", "Template")}
                value={template}
                placeholder={t("选择一个模板", "Pick a template")}
                options={TEMPLATES.map((row) => ({ value: row.id, label: t(...row.name) }))}
                onChange={(id) => {
                  const row = TEMPLATES.find((item) => item.id === id);
                  if (!row) return;
                  setTemplate(id);
                  setContent(t(...row.content));
                  if (!name.trim()) setName(t(...row.name));
                }}
              />
            </Field>
          )}
        </div>
        <Field label={t("内容", "Text")} hint={t(`${content.length} 字 · 支持 Markdown`, `${content.length} characters · Markdown`)}>
          <textarea name="content" aria-label={t("内容", "Text")} rows={14} value={content} onChange={(event) => setContent(event.target.value)} placeholder={t("告诉 AI 工具你希望它怎样工作…", "Tell the AI tool how you want it to work…")} className={AREA} spellCheck={false} />
        </Field>
      </div>
    </Dialog>
  );
}

function WriteDialog({ prompt, targets, busy, close, write }: { prompt: Prompt; targets: Target[]; busy: boolean; close: () => void; write: (tools: string[]) => void }) {
  const t = useT();
  const [picked, setPicked] = useState<string[]>([]);
  const replaced = targets.filter((target) => picked.includes(target.tool) && target.content.trim() && target.content !== prompt.content);

  return (
    <Dialog
      title={t("写入工具", "Put into tools")}
      close={close}
      footer={
        <>
          <Button onClick={close}>{t("取消", "Cancel")}</Button>
          <Button variant="primary" loading={busy} disabled={!picked.length} onClick={() => write(picked)}>
            {t(`写入（${picked.length}）`, `Write (${picked.length})`)}
          </Button>
        </>
      }
    >
      <p className="mb-3 text-sm leading-6 text-ash-600">{t(`把“${prompt.name}”写成下面这些工具的指令文件：`, `Make "${prompt.name}" the instruction file of these tools:`)}</p>
      <ul className="overflow-hidden rounded-xl border border-line-light">
        {targets.map((target) => {
          const same = target.content === prompt.content;
          return (
            <li key={target.tool} className="flex items-center gap-3 border-b border-line-light px-3.5 py-2.5 last:border-b-0">
              <Tick label={AGENT[target.tool] ?? target.tool} checked={picked.includes(target.tool)} disabled={busy || same} onChange={(on) => setPicked((current) => (on ? [...current, target.tool] : current.filter((tool) => tool !== target.tool)))} />
              <div className="min-w-0 flex-1">
                <p className="text-sm font-medium">{AGENT[target.tool] ?? target.tool}</p>
                <p className="truncate font-mono text-[11px] text-ash-500" title={target.path}>
                  {target.path}
                </p>
              </div>
              {same ? <Chip tone="success">{t("已是这条", "Already this")}</Chip> : target.content.trim() ? <Chip tone="warning">{t("会被替换", "Will be replaced")}</Chip> : <Chip>{t("新建", "New")}</Chip>}
            </li>
          );
        })}
      </ul>
      {replaced.length > 0 && <p className="mt-3 text-xs leading-5 text-ash-500">{t(`${replaced.map((target) => AGENT[target.tool]).join("、")} 原有的指令会被整份替换，旧内容自动备份。`, `The current instructions of ${replaced.map((target) => AGENT[target.tool]).join(", ")} are replaced as a whole. The old text is backed up first.`)}</p>}
    </Dialog>
  );
}

function FileDialog({ target, busy, close, save }: { target: Target; busy: boolean; close: () => void; save: (content: string) => void }) {
  const t = useT();
  const [content, setContent] = useState(target.content);
  const name = AGENT[target.tool] ?? target.tool;

  return (
    <Dialog
      wide
      title={t(`${name} 的指令文件`, `${name} instruction file`)}
      lead={<ToolIcon small tool={{ id: target.tool, name }} />}
      close={close}
      footer={
        <>
          <Button onClick={close}>{t("取消", "Cancel")}</Button>
          <Button variant="primary" loading={busy} disabled={content === target.content} onClick={() => save(content)}>
            {t("保存到文件", "Save to the file")}
          </Button>
        </>
      }
    >
      <p className="selectable mb-3 truncate font-mono text-xs text-ash-500" title={target.path}>
        {target.path}
      </p>
      <textarea name="content" aria-label={t("指令内容", "Instruction text")} rows={16} value={content} onChange={(event) => setContent(event.target.value)} className={AREA} spellCheck={false} />
      <p className="mt-3 text-xs leading-5 text-ash-500">{t("保存前会备份原来的内容。清空后保存，会移除这个文件。", "The old text is backed up before saving. Saving an empty text removes the file.")}</p>
    </Dialog>
  );
}

// ───────────────────────────── MCP servers ─────────────────────────────

const MCP_GRID = "grid grid-cols-[minmax(0,1fr)_repeat(4,64px)_128px] items-center gap-2 px-5";

/** `A=1` lines, or `Name: value` lines, as a table. Lines without the mark are left out. */
function pairs(text: string, mark: string) {
  const table: Record<string, string> = {};
  for (const line of text.split("\n")) {
    const at = line.indexOf(mark);
    const key = at > 0 ? line.slice(0, at).trim() : "";
    if (key) table[key] = line.slice(at + 1).trim();
  }
  return table;
}
const lines = (table: Record<string, string>, mark: string) =>
  Object.entries(table)
    .map(([key, value]) => `${key}${mark}${value}`)
    .join("\n");

function McpTab({ host, count }: TabProps) {
  const t = useT();
  const { data, error, loading, reload } = useRead<Mcp>("library_mcp");
  const [busy, act] = useAct(host, reload);
  const [open, setOpen] = useState<{ server?: Server }>();
  useEffect(() => {
    if (data) count("mcp", data.servers.length);
  }, [data, count]);

  if (!data) return error ? <Problem>{t.say(error)}</Problem> : <Loading label={t("正在读取 MCP 服务", "Reading the MCP servers")} rows={3} />;
  const broken = data.tools.filter((reader) => reader.error);

  return (
    <div className="animate-fade-up">
      <div className="mb-2 flex items-center justify-between gap-3 px-1">
        <h2 className="label">
          {t("MCP 服务", "MCP servers")} · {data.servers.length}
        </h2>
        <div className="flex items-center gap-1">
          <IconButton label={t("重新读取", "Read again")} loading={loading} onClick={() => void reload()}>
            <RefreshCw aria-hidden="true" />
          </IconButton>
          <Button
            icon={<Download aria-hidden="true" />}
            loading={busy === "import"}
            disabled={!!busy}
            onClick={() =>
              void act("import", async () => {
                const added = await rpc<number>("import_mcp");
                host.notify(added ? t(`已从工具中导入 ${added} 个服务`, `${added} ${added === 1 ? "server" : "servers"} imported from the tools`) : t("工具里没有新的服务可导入", "The tools have no new servers to import"));
              })
            }
          >
            {t("从工具导入", "Import from tools")}
          </Button>
          <Button variant="primary" icon={<Plus aria-hidden="true" />} disabled={!!busy} onClick={() => setOpen({})}>
            {t("添加 MCP", "Add MCP")}
          </Button>
        </div>
      </div>

      {(error || broken.length > 0) && (
        <div className="mb-3 space-y-2">
          {error && <Problem>{t.say(error)}</Problem>}
          {broken.map((reader) => (
            <Problem key={reader.tool}>
              {AGENT[reader.tool]}：{t.say(reader.error ?? "")}（{reader.path}）
            </Problem>
          ))}
        </div>
      )}

      {!data.servers.length ? (
        <Empty>{t("还没有 MCP 服务。添加一个，或把工具里已经配好的导入进来，再勾选要启用它的工具。", "No MCP servers yet. Add one, or import those your tools already have, then tick the tools that should use it.")}</Empty>
      ) : (
        <div className={CARD}>
          <div className={cx(MCP_GRID, "border-b border-line-light bg-ash-100 py-2 text-[11px] font-medium text-ash-600")}>
            <span>{t("服务", "Server")}</span>
            {data.tools.map((reader) => (
              <span key={reader.tool} className="truncate text-center" title={reader.path}>
                {SHORT[reader.tool] ?? reader.tool}
              </span>
            ))}
            <span />
          </div>
          <ul>
            {data.servers.map((server) => (
              <li key={server.name} className={cx(MCP_GRID, "border-b border-line-light py-3 last:border-b-0")}>
                <div className="min-w-0">
                  <div className="flex items-center gap-2">
                    <h3 className="truncate font-mono text-[13px] font-semibold">{server.name}</h3>
                    <Chip>{server.type}</Chip>
                    {!server.stored && <Chip tone="warning" title={t("只写在工具自己的配置里。勾选或编辑它，就会存进资源库。", "Only in a tool's own settings. Ticking or editing it keeps it in the library.")}>{t("仅在工具中", "In tools only")}</Chip>}
                  </div>
                  <p className="mt-0.5 truncate font-mono text-xs text-ash-500">{server.type === "stdio" ? [server.command, ...server.args].join(" ") : server.url}</p>
                </div>
                {data.tools.map((reader) => {
                  const on = server.tools.includes(reader.tool);
                  const unfit = reader.tool === "codex" && server.type === "sse" && !on;
                  return (
                    <span key={reader.tool} className="flex justify-center">
                      <Tick
                        label={unfit ? t("Codex 不支持 SSE 类型的服务", "Codex has no support for SSE servers") : t(`在 ${AGENT[reader.tool]} 中${on ? "停用" : "启用"} ${server.name}`, `${on ? "Turn off" : "Turn on"} ${server.name} in ${AGENT[reader.tool]}`)}
                        checked={on}
                        disabled={!!busy || !!reader.error || unfit}
                        onChange={(enabled) => void act(`toggle:${server.name}`, () => rpc("toggle_mcp", { name: server.name, tool: reader.tool, enabled }))}
                      />
                    </span>
                  );
                })}
                <div className="flex items-center justify-end gap-0.5">
                  <IconButton label={t(`编辑 ${server.name}`, `Edit ${server.name}`)} disabled={!!busy} onClick={() => setOpen({ server })}>
                    <Pencil aria-hidden="true" />
                  </IconButton>
                  <Confirm label={t("删除", "Delete")} sure={t("确认", "Sure?")} busy={busy === `delete:${server.name}`} disabled={!!busy} onConfirm={() => void act(`delete:${server.name}`, () => rpc("delete_mcp", { name: server.name }), t("已从资源库和所有工具中移除", "Removed from the library and every tool"))} />
                </div>
              </li>
            ))}
          </ul>
        </div>
      )}
      <p className="mt-3 px-1 text-xs leading-5 text-ash-500">{t("勾选即写入对应工具的配置文件，取消勾选则从中移除；工具里其余的设置不会被改动。改动在工具下次启动时生效。", "A tick writes the server into that tool's settings and clearing it takes the server out. Nothing else in the settings is touched. Tools pick the change up the next time they start.")}</p>

      {open && (
        <McpDialog
          server={open.server}
          busy={busy === "save"}
          close={() => setOpen(undefined)}
          save={async (name, spec) => {
            if (await act("save", () => rpc("save_mcp", { name, spec, previous: open.server?.name ?? null }), t("MCP 服务已保存", "The MCP server was saved"))) setOpen(undefined);
          }}
        />
      )}
    </div>
  );
}

function McpDialog({ server, busy, close, save }: { server?: Server; busy: boolean; close: () => void; save: (name: string, spec: Spec) => void }) {
  const t = useT();
  const [name, setName] = useState(server?.name ?? "");
  const [type, setType] = useState<"stdio" | "http" | "sse">(server?.type === "http" || server?.type === "sse" ? server.type : "stdio");
  const [command, setCommand] = useState(server?.command ?? "");
  const [args, setArgs] = useState(server?.args.join("\n") ?? "");
  const [env, setEnv] = useState(lines(server?.env ?? {}, "="));
  const [url, setUrl] = useState(server?.url ?? "");
  const [headers, setHeaders] = useState(lines(server?.headers ?? {}, ": "));
  const local = type === "stdio";
  const named = /^[A-Za-z0-9_-]{1,64}$/.test(name);
  const ready = named && (local ? !!command.trim() : /^https?:\/\//.test(url.trim()));

  function submit() {
    save(
      name,
      local
        ? { type, command: command.trim(), args: args.split("\n").map((line) => line.trim()).filter(Boolean), env: pairs(env, "="), url: "", headers: {} }
        : { type, command: "", args: [], env: {}, url: url.trim(), headers: pairs(headers, ":") },
    );
  }

  return (
    <Dialog
      wide
      title={server ? t("编辑 MCP 服务", "Edit the MCP server") : t("添加 MCP 服务", "Add an MCP server")}
      close={close}
      footer={
        <>
          <Button onClick={close}>{t("取消", "Cancel")}</Button>
          <Button variant="primary" loading={busy} disabled={!ready} onClick={submit}>
            {t("保存", "Save")}
          </Button>
        </>
      }
    >
      <div className="space-y-4">
        <div className="grid grid-cols-[minmax(0,1fr)_auto] items-end gap-3">
          <Field label={t("名称", "Name")} hint={name && !named ? t("只能用字母、数字、横线和下划线", "Letters, digits, - and _ only") : undefined}>
            <input name="name" aria-label={t("名称", "Name")} maxLength={64} value={name} onChange={(event) => setName(event.target.value.trim())} placeholder="context7" className={cx(INPUT, "font-mono")} spellCheck={false} />
          </Field>
          <div className="pb-1">
            <Segmented
              label={t("连接方式", "Transport")}
              value={type}
              onChange={setType}
              options={[
                { value: "stdio", label: t("本地命令", "Local command") },
                { value: "http", label: "HTTP" },
                { value: "sse", label: "SSE" },
              ]}
            />
          </div>
        </div>
        {local ? (
          <>
            <Field label={t("启动命令", "Command")}>
              <input name="command" aria-label={t("启动命令", "Command")} value={command} onChange={(event) => setCommand(event.target.value)} placeholder="npx" className={cx(INPUT, "font-mono")} spellCheck={false} />
            </Field>
            <div className="grid grid-cols-2 gap-3">
              <Field label={t("参数", "Arguments")} hint={t("每行一个", "One per line")}>
                <textarea name="args" aria-label={t("参数", "Arguments")} rows={5} value={args} onChange={(event) => setArgs(event.target.value)} placeholder={"-y\n@upstash/context7-mcp"} className={AREA} spellCheck={false} />
              </Field>
              <Field label={t("环境变量", "Environment")} hint="KEY=value">
                <textarea name="env" aria-label={t("环境变量", "Environment")} rows={5} value={env} onChange={(event) => setEnv(event.target.value)} placeholder="API_KEY=…" className={AREA} spellCheck={false} />
              </Field>
            </div>
          </>
        ) : (
          <>
            <Field label={t("服务地址", "Address")}>
              <input name="url" aria-label={t("服务地址", "Address")} value={url} onChange={(event) => setUrl(event.target.value)} placeholder="https://mcp.example.com/mcp" className={cx(INPUT, "font-mono")} spellCheck={false} />
            </Field>
            <Field label={t("请求头", "Headers")} hint={t("每行一个，Name: value", "One per line, Name: value")}>
              <textarea name="headers" aria-label={t("请求头", "Headers")} rows={4} value={headers} onChange={(event) => setHeaders(event.target.value)} placeholder="Authorization: Bearer …" className={AREA} spellCheck={false} />
            </Field>
            {type === "sse" && <p className="text-xs leading-5 text-ash-500">{t("Codex CLI 不支持 SSE 类型的服务，这个服务无法在 Codex 中启用。", "Codex CLI has no support for SSE servers, so this one cannot be turned on there.")}</p>}
          </>
        )}
        {server && server.tools.length > 0 && <p className="text-xs leading-5 text-ash-500">{t(`保存后，已启用它的工具（${server.tools.map((tool) => AGENT[tool] ?? tool).join("、")}）会一起更新。`, `The tools that have it turned on (${server.tools.map((tool) => AGENT[tool] ?? tool).join(", ")}) are updated with it.`)}</p>}
      </div>
    </Dialog>
  );
}

// ───────────────────────────── Skills ─────────────────────────────

const SKILL_GRID = "grid grid-cols-[minmax(0,1fr)_repeat(5,58px)_128px] items-center gap-2 px-5";

function SkillsTab({ host, count }: TabProps) {
  const t = useT();
  const { data, error, loading, reload } = useRead<Skills>("library_skills");
  const [busy, act] = useAct(host, reload);
  const [open, setOpen] = useState<{ skill?: Skill }>();
  useEffect(() => {
    if (data) count("skills", data.skills.filter((skill) => skill.stored).length);
  }, [data, count]);

  if (!data) return error ? <Problem>{t.say(error)}</Problem> : <Loading label={t("正在读取技能", "Reading the skills")} rows={3} />;
  const kept = data.skills.filter((skill) => skill.stored);
  const loose = data.skills.filter((skill) => !skill.stored);
  const place = (at: number) => data.places[at]?.id ?? "";

  return (
    <div className="animate-fade-up space-y-6">
      {error && <Problem>{t.say(error)}</Problem>}

      <section>
        <div className="mb-2 flex items-center justify-between gap-3 px-1">
          <h2 className="label">
            {t("资源库里的技能", "Skills in the library")} · {kept.length}
          </h2>
          <div className="flex items-center gap-1">
            <IconButton label={t("重新读取", "Read again")} loading={loading} onClick={() => void reload()}>
              <RefreshCw aria-hidden="true" />
            </IconButton>
            <Button variant="primary" icon={<Plus aria-hidden="true" />} disabled={!!busy} onClick={() => setOpen({})}>
              {t("新建技能", "New skill")}
            </Button>
          </div>
        </div>
        {!kept.length ? (
          <Empty>{t("技能是一个带 SKILL.md 的文件夹，教 AI 工具完成一类事情。资源库只保存一份，再链接到你勾选的工具里。新建一个，或把下面工具里已有的导入进来。", "A skill is a folder with a SKILL.md that teaches an AI tool one kind of job. The library keeps a single copy and links it into the tools you tick. Create one, or import what your tools already have below.")}</Empty>
        ) : (
          <div className={CARD}>
            <div className={cx(SKILL_GRID, "border-b border-line-light bg-ash-100 py-2 text-[11px] font-medium text-ash-600")}>
              <span>{t("技能", "Skill")}</span>
              {data.places.map((row) => (
                <span key={row.id} className="truncate text-center" title={row.path}>
                  {SHORT[row.id] ?? row.id}
                </span>
              ))}
              <span />
            </div>
            <ul>
              {kept.map((skill) => (
                <li key={skill.name} className={cx(SKILL_GRID, "border-b border-line-light py-3 last:border-b-0")}>
                  <div className="min-w-0">
                    <h3 className="truncate font-mono text-[13px] font-semibold">{skill.name}</h3>
                    <p className="mt-0.5 truncate text-xs text-ash-500" title={skill.description}>
                      {skill.description || t("没有说明", "No description")}
                    </p>
                  </div>
                  {skill.states.map((state, at) => (
                    <span key={place(at)} className="flex justify-center">
                      {state === "own" ? (
                        <span className="text-[11px] text-ash-500" title={t("这个工具里有一份自己的同名技能，dlazy 不会改动它。", "This tool has a skill of the same name of its own. dlazy leaves it alone.")}>
                          {t("自带", "Own")}
                        </span>
                      ) : (
                        <Tick
                          label={t(`${state === "linked" ? "从" : "放进"} ${AGENT[place(at)] ?? place(at)}${state === "linked" ? " 移除" : ""} ${skill.name}`, `${state === "linked" ? "Take" : "Put"} ${skill.name} ${state === "linked" ? "out of" : "into"} ${AGENT[place(at)] ?? place(at)}`)}
                          checked={state === "linked"}
                          disabled={!!busy}
                          onChange={(enabled) => void act(`toggle:${skill.name}`, () => rpc("toggle_skill", { name: skill.name, place: place(at), enabled }))}
                        />
                      )}
                    </span>
                  ))}
                  <div className="flex items-center justify-end gap-0.5">
                    <IconButton label={t(`编辑 ${skill.name}`, `Edit ${skill.name}`)} disabled={!!busy} onClick={() => setOpen({ skill })}>
                      <Pencil aria-hidden="true" />
                    </IconButton>
                    <Confirm label={t("删除", "Delete")} sure={t("确认", "Sure?")} busy={busy === `delete:${skill.name}`} disabled={!!busy} onConfirm={() => void act(`delete:${skill.name}`, () => rpc("delete_skill", { name: skill.name }), t("技能已移出资源库和各个工具", "The skill was taken out of the library and the tools"))} />
                  </div>
                </li>
              ))}
            </ul>
          </div>
        )}
        <p className="selectable mt-3 px-1 text-xs leading-5 text-ash-500">
          {t("保存位置：", "Kept in ")}
          <span className="font-mono">{data.store}</span>
          {t("。勾选后，工具的技能目录里会出现一个指向这里的链接；删除的技能会移到资源库的回收目录，不会直接抹掉。", ". A tick puts a link to it into the tool's skills folder. A deleted skill moves to the library's bin and is not erased.")}
        </p>
      </section>

      {loose.length > 0 && (
        <section>
          <h2 className="label mb-2 px-1">
            {t("工具里已有的技能", "Skills your tools already have")} · {loose.length}
          </h2>
          <ul className={CARD}>
            {loose.map((skill) => {
              const homes = skill.states.flatMap((state, at) => (state === "own" ? [place(at)] : []));
              return (
                <li key={skill.name} className={ROW}>
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <h3 className="truncate font-mono text-[13px] font-semibold">{skill.name}</h3>
                      {homes.map((id) => (
                        <Chip key={id}>{SHORT[id] ?? id}</Chip>
                      ))}
                    </div>
                    <p className="mt-0.5 truncate text-xs text-ash-500" title={skill.description}>
                      {skill.description || t("没有说明", "No description")}
                    </p>
                  </div>
                  <Button icon={<Download aria-hidden="true" />} loading={busy === `import:${skill.name}`} disabled={!!busy || !homes.length} onClick={() => void act(`import:${skill.name}`, () => rpc("import_skill", { name: skill.name, place: homes[0] }), t("已导入资源库，可以分发给其他工具了", "Imported. It can now be shared with the other tools"))}>
                    {t("导入资源库", "Import")}
                  </Button>
                </li>
              );
            })}
          </ul>
          <p className="mt-3 px-1 text-xs leading-5 text-ash-500">{t("导入会把技能文件夹移进资源库，并在原处留下一个链接，原来的工具照常能用。", "Importing moves the skill's folder into the library and leaves a link in its place, so the tool it came from keeps working.")}</p>
        </section>
      )}

      {open && (
        <SkillDialog
          skill={open.skill}
          busy={busy === "save"}
          report={host.report}
          close={() => setOpen(undefined)}
          create={async (name, description, body) => {
            if (await act("save", () => rpc("create_skill", { name, description, body }), t("技能已创建，勾选要使用它的工具吧", "The skill was created. Tick the tools that should use it"))) setOpen(undefined);
          }}
          save={async (content) => {
            if (await act("save", () => rpc("save_skill", { name: open.skill?.name, content }), t("技能已保存", "The skill was saved"))) setOpen(undefined);
          }}
        />
      )}
    </div>
  );
}

function SkillDialog({ skill, busy, report, close, create, save }: { skill?: Skill; busy: boolean; report: (error: unknown) => void; close: () => void; create: (name: string, description: string, body: string) => void; save: (content: string) => void }) {
  const t = useT();
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [body, setBody] = useState("");
  const [before, setBefore] = useState<string>();

  useEffect(() => {
    if (!skill) return;
    let live = true;
    rpc<string>("skill_text", { name: skill.name })
      .then((text) => {
        if (!live) return;
        setBefore(text);
        setBody(text);
      })
      .catch((error) => {
        if (!live) return;
        report(error);
        close();
      });
    return () => {
      live = false;
    };
    // Read once when the dialog opens.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [skill?.name]);

  const named = /^[A-Za-z0-9_][A-Za-z0-9._-]{0,63}$/.test(name);
  const ready = skill ? before !== undefined && !!body.trim() && body !== before : named && !!description.trim();

  return (
    <Dialog
      wide
      title={skill ? t(`编辑技能 ${skill.name}`, `Edit the skill ${skill.name}`) : t("新建技能", "New skill")}
      close={close}
      footer={
        <>
          <Button onClick={close}>{t("取消", "Cancel")}</Button>
          <Button variant="primary" loading={busy} disabled={!ready} onClick={() => (skill ? save(body) : create(name, description.trim(), body))}>
            {skill ? t("保存", "Save") : t("创建", "Create")}
          </Button>
        </>
      }
    >
      <div className="space-y-4">
        {!skill && (
          <>
            <Field label={t("名称", "Name")} hint={name && !named ? t("只能用字母、数字、点、横线和下划线", "Letters, digits, ., - and _ only") : t("也是文件夹的名字", "Also the folder's name")}>
              <input name="name" aria-label={t("名称", "Name")} maxLength={64} value={name} onChange={(event) => setName(event.target.value.trim())} placeholder="release-notes" className={cx(INPUT, "font-mono")} spellCheck={false} />
            </Field>
            <Field label={t("说明", "Description")} hint={t("AI 工具靠它判断什么时候用这个技能", "The AI tool decides from this when to use the skill")}>
              <input name="description" aria-label={t("说明", "Description")} value={description} onChange={(event) => setDescription(event.target.value)} placeholder={t("发版前整理更新日志时使用", "Use when writing release notes before a release")} className={INPUT} />
            </Field>
          </>
        )}
        <Field label={skill ? "SKILL.md" : t("做法", "How to do it")} hint={skill ? undefined : t("支持 Markdown，可以之后再补", "Markdown. It can be filled in later")}>
          <textarea name="body" aria-label={skill ? "SKILL.md" : t("做法", "How to do it")} rows={skill ? 18 : 10} value={body} disabled={!!skill && before === undefined} onChange={(event) => setBody(event.target.value)} placeholder={skill ? t("正在读取…", "Reading…") : t("一步一步写下完成这件事的做法…", "Write down, step by step, how the job is done…")} className={AREA} spellCheck={false} />
        </Field>
      </div>
    </Dialog>
  );
}
