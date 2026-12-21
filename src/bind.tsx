import { ArrowUpRight, Check, CircleAlert, LoaderCircle, RefreshCw } from "lucide-react";
import { useState } from "react";
import { rpc, signedOut, usable, type Key, type Session, type Tool } from "./api";
import { McpOption } from "./apply";
import { ToolIcon } from "./brand";
import { useT } from "./i18n";
import { Field, Problem } from "./kit";
import { Button, Chip, Dialog, Select, cx } from "./ui";

type Props = {
  tools: Tool[];
  session?: Session;
  orgId: string;
  keys: Key[];
  /** The team's keys are being read. */
  loading: boolean;
  switchTeam: (id: string) => void;
  signIn: () => void;
  manage: () => void;
  close: () => void;
  /** A tool's configuration was written, or writing it failed half way: the list is read again. */
  changed: () => void;
  /** The sign-in was lost while tools were being connected. */
  expired: (message: string) => void;
};

type Result = "waiting" | "working" | "done" | string;

/**
 * The tools one key can be written into: installed, configurable and in a state dlazy may
 * touch. Two tools that read the same file count once, under the one that owns the file.
 */
export function bindable(tools: Tool[]) {
  const ready = tools.filter((tool) => tool.installed && tool.protocol && !tool.config_error && !tool.applied?.conflict);
  return ready.filter((tool) => !tool.shares || !ready.some((other) => other.id === tool.shares));
}

/** Writes one API key into every chosen tool, one after the other. */
export function BindDialog({ tools, session, orgId, keys, loading, switchTeam, signIn, manage, close, changed, expired }: Props) {
  const t = useT();
  const rows = bindable(tools);
  const choices = keys.filter(usable);
  const [keyId, setKeyId] = useState("");
  const [picked, setPicked] = useState(() => new Set(rows.filter((tool) => !tool.applied).map((tool) => tool.id)));
  const [results, setResults] = useState<Record<string, Result>>();
  const [working, setWorking] = useState(false);
  const [mcp, setMcp] = useState(true);
  const key = choices.find((row) => row.id === keyId) ?? choices[0];
  const chosen = rows.filter((tool) => picked.has(tool.id));
  const title = t("一键绑定", "Connect in one go");
  const dismiss = () => {
    if (!working) close();
  };

  async function submit() {
    if (!key || !chosen.length) return;
    setWorking(true);
    const next: Record<string, Result> = Object.fromEntries(chosen.map((tool) => [tool.id, "waiting"]));
    setResults(next);
    for (const tool of chosen) {
      next[tool.id] = "working";
      setResults({ ...next });
      try {
        // The default model is used everywhere. One tool at a time can be given its own model.
        await rpc("apply_tool", { toolId: tool.id, keyId: key.id, orgId, model: null, replace: !!tool.applied, mcp: tool.mcp && mcp });
        next[tool.id] = "done";
      } catch (reason) {
        const message = String(reason);
        if (signedOut(message)) {
          changed();
          expired(message);
          return;
        }
        next[tool.id] = message;
      }
      setResults({ ...next });
    }
    setWorking(false);
    changed();
  }

  if (!session) {
    return (
      <Dialog title={title} close={close}>
        <p className="text-sm leading-6 text-ash-600">{t("绑定前需要先登录 dlazy 账号。登录在浏览器里完成，授权后回到这里继续。", "Sign in to your dlazy account first. Sign-in happens in the browser; come back here once you have approved it.")}</p>
        <Button
          variant="primary"
          size="md"
          className="mt-5 w-full"
          icon={<ArrowUpRight aria-hidden="true" />}
          onClick={() => {
            close();
            signIn();
          }}
        >
          {t("在浏览器登录", "Sign in with browser")}
        </Button>
      </Dialog>
    );
  }

  const finished = !!results && !working;
  const succeeded = Object.values(results ?? {}).filter((result) => result === "done").length;
  const failures = Object.values(results ?? {}).filter((result) => !["waiting", "working", "done"].includes(result)).length;

  return (
    <Dialog
      wide
      title={title}
      close={dismiss}
      footer={
        finished ? (
          <>
            <p className="mr-auto text-[13px] text-ash-600">{failures ? t.format("{0} 个已接入，{1} 个未成功。", "{0} connected, {1} failed.", succeeded, failures) : t.format("{0} 个工具已接入，重新启动工具后生效。", "{0} tools connected. Restart them for it to take effect.", succeeded)}</p>
            <Button size="md" variant="primary" onClick={close}>
              {t("完成", "Done")}
            </Button>
          </>
        ) : (
          <>
            <Button size="md" variant="ghost" disabled={working} onClick={close}>
              {t("取消", "Cancel")}
            </Button>
            <Button size="md" variant="primary" loading={working} disabled={!key || loading || !chosen.length} onClick={() => void submit()}>
              {working ? t("正在写入…", "Writing…") : t.format("开始绑定（{0}）", "Connect {0}", chosen.length)}
            </Button>
          </>
        )
      }
    >
      <div className="space-y-4">
        <p className="text-sm leading-6 text-ash-600">{t("选一把 API Key，一次写进下面勾选的工具。每个工具原来的配置都会留底，随时可以单独恢复。", "Pick an API key and write it into every tool ticked below. Each tool's original configuration is kept, and each can be restored on its own.")}</p>
        <div className="grid grid-cols-2 gap-3 max-[640px]:grid-cols-1">
          <Field label={t("团队", "Team")}>
            <Select label={t("团队", "Team")} value={orgId} placeholder={t("选择团队", "Choose a team")} disabled={working || finished || loading} options={session.orgs.map((org) => ({ value: org.id, label: org.name }))} onChange={switchTeam} />
          </Field>
          <Field label="API Key">
            {choices.length ? (
              <Select label="API Key" value={key?.id ?? ""} disabled={working || finished || loading} options={choices.map((row) => ({ value: row.id, label: row.name, hint: `••••${row.key_last4}` }))} onChange={setKeyId} />
            ) : (
              <div className="flex h-10 items-center gap-1 rounded-lg border border-dashed border-line-strong pl-3 pr-1">
                <p className="min-w-0 flex-1 truncate text-[13px] text-ash-600">{loading ? t("正在读取…", "Reading…") : orgId ? t("没有可用的 API Key", "No usable API key") : t("请先选择团队", "Choose a team first")}</p>
                {!loading && orgId && (
                  <>
                    <Button variant="ghost" icon={<RefreshCw aria-hidden="true" />} onClick={() => switchTeam(orgId)}>
                      {t("刷新", "Refresh")}
                    </Button>
                    <Button variant="ghost" icon={<ArrowUpRight aria-hidden="true" />} onClick={manage}>
                      {t("去创建", "Create")}
                    </Button>
                  </>
                )}
              </div>
            )}
          </Field>
        </div>

        <Field label={t.format("本机可绑定的工具 · {0}", "Tools on this computer · {0}", rows.length)}>
          {rows.length ? (
            <ul className="scrollbar-thin grid max-h-72 grid-cols-2 gap-2 overflow-y-auto max-[640px]:grid-cols-1">
              {rows.map((tool) => {
                const result = results?.[tool.id];
                const on = picked.has(tool.id);
                const failed = result && !["waiting", "working", "done"].includes(result);
                return (
                  <li key={tool.id}>
                    <button
                      type="button"
                      role="checkbox"
                      aria-checked={on}
                      disabled={!!results}
                      onClick={() => {
                        const next = new Set(picked);
                        if (on) next.delete(tool.id);
                        else next.add(tool.id);
                        setPicked(next);
                      }}
                      className={cx(
                        "flex w-full items-center gap-3 rounded-xl border px-3 py-2.5 text-left transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary",
                        on ? "border-primary bg-primary/[0.04]" : "border-line-medium hover:border-line-strong",
                        results && !on && "opacity-50",
                      )}
                    >
                      <ToolIcon tool={tool} small />
                      <span className="min-w-0 flex-1">
                        <span className="block truncate text-sm font-medium">{tool.name}</span>
                        <span className={cx("block truncate text-xs", failed ? "text-destructive" : "text-ash-500")} title={failed ? t.say(result) : undefined}>
                          {failed ? t.say(result) : result === "done" ? t("已接入", "Connected") : result === "working" ? t("正在写入…", "Writing…") : tool.applied ? t.format("已接入 · {0}", "Connected · {0}", tool.applied.key_name) : t.displayName(tool.vendor)}
                        </span>
                      </span>
                      {result === "working" ? (
                        <LoaderCircle className="size-4 shrink-0 animate-spin text-ash-500" aria-hidden="true" />
                      ) : result === "done" ? (
                        <Check className="size-4 shrink-0 text-success" aria-hidden="true" />
                      ) : failed ? (
                        <CircleAlert className="size-4 shrink-0 text-destructive" aria-hidden="true" />
                      ) : (
                        <span className={cx("flex size-4 shrink-0 items-center justify-center rounded border", on ? "border-primary bg-primary text-white" : "border-line-strong bg-white")}>{on && <Check className="size-3" strokeWidth={3} aria-hidden="true" />}</span>
                      )}
                    </button>
                  </li>
                );
              })}
            </ul>
          ) : (
            <p className="rounded-xl border border-dashed border-line-strong px-4 py-6 text-center text-[13px] leading-5 text-ash-600">{t("本机还没有可以绑定的工具。先到「工具」页安装一个，再回来绑定。", "No tool on this computer can be connected yet. Install one from the Tools page, then come back.")}</p>
          )}
        </Field>

        {!results && chosen.some((tool) => tool.mcp) && <McpOption checked={mcp} disabled={working} onChange={setMcp} />}
        {!results && rows.some((tool) => tool.applied) && (
          <p className="flex items-center gap-2 text-[13px] leading-5 text-ash-600">
            <Chip>{t("已接入", "Connected")}</Chip>
            {t("的工具默认不勾选；勾上会换成这把 API Key。", "tools start unticked. Tick one to switch it to this API key.")}
          </p>
        )}
        {finished && failures > 0 && <Problem>{t("未成功的工具保持原样，可以回到列表里单独接入查看原因。", "Tools that failed were left as they were. Connect them one by one from the list to see why.")}</Problem>}
      </div>
    </Dialog>
  );
}
