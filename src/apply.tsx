import { ArrowUpRight, Info, RefreshCw } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { rpc, signedOut, usable, type Key, type Model, type Session, type Tool } from "./api";
import { ToolIcon } from "./brand";
import { Button, Dialog, Select, cx } from "./ui";

type Props = {
  tool: Tool;
  /** The tool that reads the same configuration file. */
  peer?: Tool;
  session?: Session;
  orgId: string;
  keys: Key[];
  /** The team's keys are being read. */
  loading: boolean;
  switchTeam: (id: string) => void;
  signIn: () => void;
  manage: () => void;
  close: () => void;
  /** The key is in the tool's configuration. */
  done: () => void;
  /** Applying failed; the tool list may have changed. */
  failed: (message: string) => void;
};

function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div>
      <p className="mb-1.5 text-[13px] font-medium text-ash-700">{label}</p>
      {children}
    </div>
  );
}

function Choice({ checked, title, text, onSelect }: { checked: boolean; title: string; text: string; onSelect: () => void }) {
  return (
    <button
      type="button"
      role="radio"
      aria-checked={checked}
      onClick={onSelect}
      className={cx(
        "flex w-full items-start gap-3 rounded-xl border px-3.5 py-3 text-left transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary",
        checked ? "border-primary bg-primary/[0.04]" : "border-line-medium hover:border-line-strong",
      )}
    >
      <span className={cx("mt-0.5 flex size-4 shrink-0 items-center justify-center rounded-full border", checked ? "border-primary" : "border-line-strong")}>
        {checked && <span className="size-2 rounded-full bg-primary" />}
      </span>
      <span className="min-w-0">
        <span className="block text-sm font-medium">{title}</span>
        <span className="mt-0.5 block text-[13px] leading-5 text-ash-600">{text}</span>
      </span>
    </button>
  );
}

/** Chooses the team, the API key and the model, then writes them into the tool. */
export function ApplyDialog({ tool, peer, session, orgId, keys, loading, switchTeam, signIn, manage, close, done, failed }: Props) {
  const before = tool.applied;
  const choices = keys.filter(usable);
  const [keyId, setKeyId] = useState("");
  const [custom, setCustom] = useState(!!before?.model);
  const [models, setModels] = useState<Model[]>();
  const [model, setModel] = useState(before?.model ?? "");
  const [working, setWorking] = useState(false);
  const [error, setError] = useState("");
  const key = choices.find((row) => row.id === keyId) ?? choices[0];
  const forced = custom && !tool.select_in_tool;

  useEffect(() => {
    if (!forced || !key) return;
    let cancelled = false;
    setModels(undefined);
    setError("");
    rpc<Model[]>("tool_models", { toolId: tool.id, keyId: key.id, orgId })
      .then((result) => {
        if (cancelled) return;
        setModels(result);
        setModel((current) => (result.some((row) => row.id === current) ? current : (result[0]?.id ?? "")));
      })
      .catch((reason) => {
        if (cancelled) return;
        setModels([]);
        if (signedOut(String(reason))) failed(String(reason));
        else setError(String(reason));
      });
    return () => {
      cancelled = true;
    };
  }, [forced, key?.id, orgId, tool.id]);

  async function submit() {
    if (!key) return;
    setWorking(true);
    setError("");
    try {
      await rpc("apply_tool", { toolId: tool.id, keyId: key.id, orgId, model: forced ? model : null, replace: !!before });
      done();
    } catch (reason) {
      setWorking(false);
      // Replacing a key restores the old configuration first, so the list is read again.
      failed(String(reason));
      if (!signedOut(String(reason))) setError(String(reason));
    }
  }

  const title = `${before ? "更换" : "接入"} ${tool.name}`;
  const lead = <ToolIcon tool={tool} />;
  const dismiss = () => {
    if (!working) close();
  };

  if (!session) {
    return (
      <Dialog title={title} lead={lead} close={dismiss}>
        <p className="text-sm leading-6 text-ash-600">接入前需要先登录 dlazy 账号。登录在浏览器里完成，授权后回到这里继续。</p>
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
          在浏览器登录
        </Button>
      </Dialog>
    );
  }

  const notes = [
    tool.select_in_tool && "接入后，请在工具自己的模型菜单里选择 dlazy 提供的模型。",
    tool.id === "agy" && "接入后，请用这里的「启动」按钮打开 Antigravity CLI。",
    peer && `${tool.name} 和 ${peer.name} 共用同一份配置，接入后两者同时生效。`,
    "重新启动工具后生效，随时可以一键恢复原样。",
  ].filter((note): note is string => !!note);

  return (
    <Dialog
      title={title}
      lead={lead}
      close={dismiss}
      footer={
        <>
          <Button size="md" variant="ghost" disabled={working} onClick={close}>
            取消
          </Button>
          <Button size="md" variant="primary" loading={working} disabled={!key || loading || (forced && !model)} onClick={() => void submit()}>
            {working ? "正在写入…" : before ? "确认更换" : "确认接入"}
          </Button>
        </>
      }
    >
      <div className="space-y-4">
        {before && (
          <p className="rounded-lg bg-ash-200 px-3 py-2 text-[13px] text-ash-600">
            当前使用：{before.team_name} · {before.key_name}
          </p>
        )}
        <Field label="团队">
          <Select label="团队" value={orgId} placeholder="选择团队" disabled={working || loading} options={session.orgs.map((org) => ({ value: org.id, label: org.name }))} onChange={switchTeam} />
        </Field>
        <Field label="API Key">
          {choices.length ? (
            <Select
              label="API Key"
              value={key?.id ?? ""}
              disabled={working || loading}
              options={choices.map((row) => ({ value: row.id, label: row.name, hint: `••••${row.key_last4}` }))}
              onChange={setKeyId}
            />
          ) : (
            <div className="flex items-center gap-2 rounded-lg border border-dashed border-line-strong px-3 py-2.5">
              <p className="min-w-0 flex-1 text-[13px] leading-5 text-ash-600">{loading ? "正在读取 API Key…" : orgId ? "这个团队里还没有你创建的可用 API Key。" : "请先选择团队。"}</p>
              {!loading && orgId && (
                <>
                  <Button variant="ghost" icon={<RefreshCw aria-hidden="true" />} onClick={() => switchTeam(orgId)}>
                    刷新
                  </Button>
                  <Button icon={<ArrowUpRight aria-hidden="true" />} onClick={manage}>
                    去网页创建
                  </Button>
                </>
              )}
            </div>
          )}
        </Field>
        {!tool.select_in_tool && (
          <Field label="模型">
            <div role="radiogroup" aria-label="模型" className="space-y-2">
              <Choice checked={!custom} title="使用默认模型（推荐）" text={tool.catalog ? "自动写入 dlazy 的模型列表和推荐的默认模型。" : "保持工具自己的模型设置，适合大多数人。"} onSelect={() => setCustom(false)} />
              <Choice checked={custom} title="指定模型" text="让工具固定使用你选的这一个模型。" onSelect={() => setCustom(true)} />
            </div>
            {custom && (
              <div className="mt-2">
                <Select
                  label="模型"
                  up
                  search
                  value={model}
                  disabled={working || !models?.length}
                  placeholder={!key ? "请先选择 API Key" : !models ? "正在读取模型…" : models.length ? "选择模型" : "没有可用的模型"}
                  options={(models ?? []).map((row) => (row.name && row.name !== row.id ? { value: row.id, label: row.name, hint: row.id } : { value: row.id, label: row.id }))}
                  onChange={setModel}
                />
              </div>
            )}
          </Field>
        )}
        <ul className="space-y-1.5">
          {notes.map((note) => (
            <li key={note} className="flex gap-2 text-[13px] leading-5 text-ash-600">
              <Info className="mt-[3px] size-3.5 shrink-0 text-ash-500" aria-hidden="true" />
              {note}
            </li>
          ))}
        </ul>
        {error && (
          <p role="alert" className="selectable rounded-lg bg-destructive/[0.08] px-3 py-2 text-[13px] leading-5 text-destructive">
            {error}
          </p>
        )}
      </div>
    </Dialog>
  );
}
