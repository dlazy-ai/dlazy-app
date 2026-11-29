import { Check, Copy, Search, X } from "lucide-react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { useT, type T } from "./i18n";
import { Button, IconButton, cx } from "./ui";

export const CARD = "overflow-hidden rounded-2xl border border-line-light bg-white";
export const ROW = "flex items-center gap-4 border-b border-line-light px-5 py-3.5 last:border-b-0";
export const INPUT = "h-10 w-full rounded-lg border border-line-medium bg-ash-100 px-3 text-sm outline-none placeholder:text-ash-500 focus:border-line-strong disabled:opacity-60";
export const AREA = "scrollbar-thin block w-full resize-none rounded-lg border border-line-medium bg-ash-100 px-3 py-2.5 font-mono text-[13px] leading-5 outline-none placeholder:text-ash-500 focus:border-line-strong disabled:opacity-60";

/** What every page of the window is given to talk to the user. */
export type Host = {
  /** Shows a failure. A lost sign-in also signs the window out. */
  report: (error: unknown) => void;
  /** Shows that something worked. */
  notify: (message: string) => void;
};

/** The heading of a page: a small label, the title with its last words in the brand face, and a lead. */
export function PageHead({ eyebrow, title, accent, text, children }: { eyebrow: string; title: string; accent: string; text: string; children?: ReactNode }) {
  return (
    <div className="mb-8 flex items-end justify-between gap-6">
      <div className="min-w-0">
        <p className="eyebrow">{eyebrow}</p>
        <h1 className="mt-3 text-balance font-display text-[34px] font-bold leading-[1.1] tracking-tight">
          {title} <span className="font-pixel font-normal tracking-normal text-primary">{accent}</span>
        </h1>
        <p className="mt-3 max-w-xl text-[15px] leading-6 text-ash-600">{text}</p>
      </div>
      {children}
    </div>
  );
}

/** The figures to the right of a page heading. */
export function Figures({ rows }: { rows: [label: string, value: ReactNode][] }) {
  return (
    <dl className="flex shrink-0 gap-7 pb-1 max-[720px]:hidden">
      {rows.map(([label, value]) => (
        <div key={label} className="text-right">
          <dd className="font-display text-2xl font-bold tabular-nums">{value}</dd>
          <dt className="text-[10px] uppercase tracking-wider text-ash-500">{label}</dt>
        </div>
      ))}
    </dl>
  );
}

export function SearchBox({ label, value, onChange, wide }: { label: string; value: string; onChange: (value: string) => void; wide?: boolean }) {
  const t = useT();
  return (
    <label className={cx("flex h-8 items-center gap-2 rounded-lg border border-line-medium bg-white px-2.5 focus-within:border-line-strong", wide ? "w-64" : "w-48")}>
      <Search className="size-3.5 shrink-0 text-ash-500" aria-hidden="true" />
      <input name="search" aria-label={label} placeholder={label} value={value} onChange={(event) => onChange(event.target.value)} className="w-full min-w-0 bg-transparent text-[13px] outline-none placeholder:text-ash-500" />
      {value && (
        <button type="button" aria-label={t("清空搜索", "Clear search")} onClick={() => onChange("")} className="text-ash-500 hover:text-ash-900">
          <X className="size-3.5" aria-hidden="true" />
        </button>
      )}
    </label>
  );
}

export function Problem({ children }: { children: ReactNode }) {
  return (
    <p role="alert" className="selectable rounded-lg bg-destructive/[0.08] px-3 py-2 text-[13px] leading-5 text-destructive">
      {children}
    </p>
  );
}

export function Empty({ children }: { children: ReactNode }) {
  return <div className={cx(CARD, "px-5 py-12 text-center text-sm leading-6 text-ash-600")}>{children}</div>;
}

/** Grey rows shown while a list is being read. */
export function Loading({ label, rows = 4 }: { label: string; rows?: number }) {
  return (
    <ul className={CARD} aria-label={label}>
      {Array.from({ length: rows }, (_, row) => (
        <li key={row} className={cx(ROW, "animate-pulse")}>
          <span className="size-10 rounded-xl bg-ash-300" />
          <span className="flex-1 space-y-2">
            <span className="block h-3.5 w-36 rounded bg-ash-300" />
            <span className="block h-3 w-52 rounded bg-ash-300/70" />
          </span>
        </li>
      ))}
    </ul>
  );
}

export function Field({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <div>
      <p className="mb-1.5 flex items-baseline justify-between gap-3 text-[13px] font-medium text-ash-700">
        {label}
        {hint && <span className="text-xs font-normal text-ash-500">{hint}</span>}
      </p>
      {children}
    </div>
  );
}

/** A check box drawn like the rest of the app. */
export function Tick({ label, checked, disabled, onChange }: { label: string; checked: boolean; disabled?: boolean; onChange: (checked: boolean) => void }) {
  return (
    <button
      type="button"
      role="checkbox"
      aria-label={label}
      title={label}
      aria-checked={checked}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={cx(
        "flex size-5 shrink-0 items-center justify-center rounded-md border transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary disabled:opacity-40",
        checked ? "border-primary bg-primary text-white" : "border-line-strong bg-white hover:border-ash-500",
      )}
    >
      {checked && <Check className="size-3.5" strokeWidth={3} aria-hidden="true" />}
    </button>
  );
}

/** Copies text and remembers for a moment which piece was copied. */
export function useCopy(): [copied: string, copy: (id: string, value: string) => void] {
  const [copied, setCopied] = useState("");
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  return [
    copied,
    (id, value) => {
      void navigator.clipboard.writeText(value).then(() => {
        setCopied(id);
        clearTimeout(timer.current);
        timer.current = setTimeout(() => setCopied(""), 1600);
      });
    },
  ];
}

/** A command the user can read, select and copy. */
export function Command({ value, copied, copy }: { value: string; copied: boolean; copy: () => void }) {
  const t = useT();
  return (
    <div className="flex items-center gap-1 rounded-lg border border-line-light bg-ash-100 py-0.5 pl-3 pr-0.5">
      <code className="selectable scrollbar-thin min-w-0 flex-1 overflow-x-auto whitespace-nowrap font-mono text-xs leading-7 text-ash-700">{value}</code>
      <IconButton label={copied ? t("已复制", "Copied") : t("复制命令", "Copy the command")} onClick={copy} className="size-7">
        {copied ? <Check className="text-success" aria-hidden="true" /> : <Copy aria-hidden="true" />}
      </IconButton>
    </div>
  );
}

/** A button that asks once more before it does something that cannot be undone. */
export function Confirm({ label, sure, busy, disabled, icon, onConfirm }: { label: string; sure: string; busy?: boolean; disabled?: boolean; icon?: ReactNode; onConfirm: () => void }) {
  const [armed, setArmed] = useState(false);
  useEffect(() => {
    if (!armed) return;
    const timer = setTimeout(() => setArmed(false), 3000);
    return () => clearTimeout(timer);
  }, [armed]);
  return (
    <Button
      variant="ghost"
      icon={icon}
      loading={busy}
      disabled={disabled}
      className={armed ? "bg-destructive/10 text-destructive hover:bg-destructive/15 hover:text-destructive" : undefined}
      onClick={() => {
        if (armed) onConfirm();
        setArmed(!armed);
      }}
    >
      {armed ? sure : label}
    </Button>
  );
}

const pad = (value: number) => String(value).padStart(2, "0");

/** `1234567` reads `1.23M`. */
export function compact(value: number) {
  if (value < 10_000) return value.toLocaleString("en-US");
  if (value < 1_000_000) return `${(value / 1_000).toFixed(value < 100_000 ? 1 : 0)}K`;
  if (value < 1_000_000_000) return `${(value / 1_000_000).toFixed(value < 100_000_000 ? 2 : 1)}M`;
  return `${(value / 1_000_000_000).toFixed(2)}B`;
}

export function bytes(value: number) {
  if (value < 1024) return `${value} B`;
  if (value < 1024 * 1024) return `${(value / 1024).toFixed(0)} KB`;
  return `${(value / 1024 / 1024).toFixed(1)} MB`;
}

/** The day and minute of a moment, in the computer's own time zone. */
export function stamp(time: number) {
  const date = new Date(time);
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

export function ago(time: number, t: T) {
  const minutes = Math.floor((Date.now() - time) / 60_000);
  if (minutes < 1) return t("刚刚", "just now");
  if (minutes < 60) return t(`${minutes} 分钟前`, `${minutes} min ago`);
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return t(`${hours} 小时前`, `${hours} h ago`);
  const days = Math.floor(hours / 24);
  if (days < 30) return t(`${days} 天前`, days === 1 ? "yesterday" : `${days} days ago`);
  return stamp(time).slice(0, 10);
}

/** The last part of a folder path: the name people know a project by. */
export const folder = (path: string) => path.split(/[\\/]/).filter(Boolean).pop() ?? path;
