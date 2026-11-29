import { Check, ChevronDown, CircleCheck, LoaderCircle, Search, TriangleAlert, X } from "lucide-react";
import { useEffect, useRef, useState, type ButtonHTMLAttributes, type KeyboardEvent, type ReactNode } from "react";
import { useT } from "./i18n";

export const cx = (...parts: (string | false | null | undefined)[]) => parts.filter(Boolean).join(" ");

const FOCUS = "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary";
const POPUP = "absolute z-30 rounded-xl border border-line-medium bg-white p-1 shadow-lg shadow-black/[0.08] animate-pop";

const VARIANT = {
  primary: "bg-primary text-white hover:bg-primary-hover",
  secondary: "border border-line-medium bg-white text-ash-900 hover:border-line-strong",
  ghost: "text-ash-700 hover:bg-black/[0.05] hover:text-ash-900",
};
const SIZE = { sm: "h-8 px-3 text-[13px]", md: "h-10 px-4 text-sm" };

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & { variant?: keyof typeof VARIANT; size?: keyof typeof SIZE; icon?: ReactNode; loading?: boolean };

export function Button({ variant = "secondary", size = "sm", icon, loading, disabled, className, children, ...rest }: ButtonProps) {
  return (
    <button
      type="button"
      {...rest}
      disabled={disabled || loading}
      className={cx("inline-flex shrink-0 items-center justify-center gap-1.5 whitespace-nowrap rounded-lg font-medium transition-colors duration-150 disabled:opacity-50 [&_svg]:size-3.5", FOCUS, SIZE[size], VARIANT[variant], className)}
    >
      {loading ? <LoaderCircle className="animate-spin" aria-hidden="true" /> : icon}
      {children}
    </button>
  );
}

export function IconButton({ label, loading, children, className, ...rest }: ButtonHTMLAttributes<HTMLButtonElement> & { label: string; loading?: boolean }) {
  return (
    <button
      type="button"
      {...rest}
      aria-label={label}
      title={label}
      className={cx("flex size-8 shrink-0 items-center justify-center rounded-lg text-ash-600 transition-colors hover:bg-black/[0.05] hover:text-ash-900 disabled:opacity-50 [&_svg]:size-4", FOCUS, className)}
    >
      {loading ? <LoaderCircle className="animate-spin" aria-hidden="true" /> : children}
    </button>
  );
}

const TONE = {
  plain: "border border-line-light bg-white text-ash-700",
  brand: "bg-primary/10 text-primary-strong",
  success: "bg-success/10 text-success",
  warning: "bg-warning/15 text-[#8a5a0a]",
  danger: "bg-destructive/10 text-destructive",
};

export function Chip({ tone = "plain", title, children }: { tone?: keyof typeof TONE; title?: string; children: ReactNode }) {
  return <span title={title} className={cx("inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded-full px-2 py-0.5 text-[11px] font-medium [&_svg]:size-3", TONE[tone])}>{children}</span>;
}

export function Switch({ label, checked, disabled, onChange }: { label: string; checked: boolean; disabled?: boolean; onChange: (checked: boolean) => void }) {
  return (
    <button
      type="button"
      role="switch"
      aria-label={label}
      aria-checked={checked}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={cx("relative h-6 w-10 shrink-0 rounded-full transition-colors duration-150 disabled:opacity-50", FOCUS, checked ? "bg-primary" : "bg-ash-400")}
    >
      <span className={cx("absolute left-0.5 top-0.5 size-5 rounded-full bg-white shadow-sm transition-transform duration-150", checked && "translate-x-4")} />
    </button>
  );
}

/** The pill switch of the public site. */
export function Segmented<T extends string>({ label, value, options, onChange, small }: { label: string; value: T; options: { value: T; label: string; count?: number; dot?: boolean }[]; onChange: (value: T) => void; small?: boolean }) {
  return (
    <div role="group" aria-label={label} className="inline-flex items-center rounded-full bg-ash-400/70 p-1 ring-1 ring-black/[0.05]">
      {options.map((option) => (
        <button
          key={option.value}
          type="button"
          aria-pressed={option.value === value}
          onClick={() => onChange(option.value)}
          className={cx(
            "inline-flex items-center gap-1.5 whitespace-nowrap rounded-full font-semibold transition-colors duration-150",
            FOCUS,
            small ? "h-7 px-3 text-[13px]" : "h-8 px-4 text-sm",
            option.value === value ? "bg-white text-ash-900 shadow-sm" : "text-ash-600 hover:text-ash-900",
          )}
        >
          {option.label}
          {option.count !== undefined && <span className="font-mono text-[11px] font-medium tabular-nums text-ash-500">{option.count}</span>}
          {option.dot && <span className="size-1.5 rounded-full bg-primary" />}
        </button>
      ))}
    </div>
  );
}

/** Closes a popup when the user presses outside of it. */
function useDismiss(open: boolean, close: () => void) {
  const root = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const outside = (event: MouseEvent) => {
      if (!root.current?.contains(event.target as Node)) close();
    };
    document.addEventListener("mousedown", outside);
    return () => document.removeEventListener("mousedown", outside);
  }, [open]);
  return root;
}

export type Option = { value: string; label: string; hint?: string };

type SelectProps = {
  label: string;
  value: string;
  options: Option[];
  onChange: (value: string) => void;
  placeholder?: string;
  /** Shows a filter box above the options. */
  search?: boolean;
  disabled?: boolean;
  small?: boolean;
  /** Opens above the field, for a field near the bottom of the window. */
  up?: boolean;
  /** Lines the options up with the right edge of the field. */
  end?: boolean;
};

export function Select({ label, value, options, onChange, placeholder, search, disabled, small, up, end }: SelectProps) {
  const t = useT();
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [cursor, setCursor] = useState(0);
  const trigger = useRef<HTMLButtonElement>(null);
  const root = useDismiss(open, () => setOpen(false));
  const current = options.find((option) => option.value === value);
  const needle = query.trim().toLowerCase();
  const shown = needle ? options.filter((option) => `${option.label} ${option.hint ?? ""}`.toLowerCase().includes(needle)) : options;

  function show() {
    setQuery("");
    setCursor(Math.max(0, options.findIndex((option) => option.value === value)));
    setOpen(true);
  }
  function hide() {
    setOpen(false);
    trigger.current?.focus();
  }
  function pick(option: Option) {
    hide();
    if (option.value !== value) onChange(option.value);
  }
  function keys(event: KeyboardEvent<HTMLDivElement>) {
    if (!open) {
      if (!disabled && (event.key === "ArrowDown" || event.key === "ArrowUp")) {
        event.preventDefault();
        show();
      }
      return;
    }
    if (event.key === "Escape") {
      // An open list closes first, the dialog around it stays.
      event.preventDefault();
      event.stopPropagation();
      hide();
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      setCursor((index) => Math.max(0, Math.min(shown.length - 1, index + (event.key === "ArrowDown" ? 1 : -1))));
    } else if (event.key === "Enter") {
      event.preventDefault();
      const option = shown[cursor];
      if (option) pick(option);
    } else if (event.key === "Tab") {
      setOpen(false);
    }
  }

  return (
    <div ref={root} className="relative" onKeyDown={keys}>
      <button
        ref={trigger}
        type="button"
        aria-label={label}
        aria-haspopup="listbox"
        aria-expanded={open}
        disabled={disabled}
        onClick={() => (open ? setOpen(false) : show())}
        className={cx(
          "flex w-full items-center gap-2 rounded-lg border border-line-medium bg-white text-left transition-colors hover:border-line-strong disabled:opacity-60",
          FOCUS,
          small ? "h-8 px-2.5 text-[13px]" : "h-10 px-3 text-sm",
        )}
      >
        <span className={cx("min-w-0 flex-1 truncate", !current && "text-ash-500")}>{current?.label ?? placeholder ?? t("请选择", "Choose")}</span>
        {current?.hint && !small && <span className="shrink-0 font-mono text-[11px] text-ash-500">{current.hint}</span>}
        <ChevronDown className={cx("size-4 shrink-0 text-ash-500 transition-transform", open && "rotate-180")} aria-hidden="true" />
      </button>
      {open && (
        <div className={cx(POPUP, "w-max min-w-full max-w-80", end ? "right-0" : "left-0", up ? "bottom-full mb-1.5" : "top-full mt-1.5")}>
          {search && (
            <label className="mb-1 flex items-center gap-2 border-b border-line-light px-2.5 pb-1">
              <Search className="size-3.5 shrink-0 text-ash-500" aria-hidden="true" />
              <input
                autoFocus
                name="filter"
                aria-label={t.format("搜索{0}", "Search {0}", label)}
                placeholder={t("搜索", "Search")}
                value={query}
                onChange={(event) => {
                  setQuery(event.target.value);
                  setCursor(0);
                }}
                className="h-8 w-full min-w-0 bg-transparent text-sm outline-none placeholder:text-ash-500"
              />
            </label>
          )}
          <ul role="listbox" aria-label={label} className="scrollbar-thin max-h-52 overflow-y-auto">
            {shown.map((option, index) => (
              <li
                key={option.value}
                role="option"
                aria-selected={option.value === value}
                ref={index === cursor ? (element) => element?.scrollIntoView({ block: "nearest" }) : undefined}
                onMouseEnter={() => setCursor(index)}
                onMouseDown={(event) => event.preventDefault()}
                onClick={() => pick(option)}
                className={cx("flex cursor-pointer items-center gap-3 rounded-md px-2.5 py-1.5 text-sm", index === cursor && "bg-black/[0.05]")}
              >
                <span className="min-w-0 flex-1">
                  <span className="block truncate">{option.label}</span>
                  {option.hint && <span className="block truncate font-mono text-[11px] text-ash-500">{option.hint}</span>}
                </span>
                {option.value === value && <Check className="size-4 shrink-0 text-primary" aria-hidden="true" />}
              </li>
            ))}
            {!shown.length && <li className="px-2.5 py-2 text-sm text-ash-500">{t("没有匹配的选项", "Nothing matches")}</li>}
          </ul>
        </div>
      )}
    </div>
  );
}

/** `side` is the menu at the foot of a side bar: as wide as the bar, opening upwards. */
export function Menu({ label, trigger, heading, items, side }: { label: string; trigger: ReactNode; heading?: ReactNode; items: { label: string; icon: ReactNode; onSelect: () => void }[]; side?: boolean }) {
  const [open, setOpen] = useState(false);
  const root = useDismiss(open, () => setOpen(false));
  return (
    <div
      ref={root}
      className="relative"
      onKeyDown={(event) => {
        if (open && event.key === "Escape") setOpen(false);
      }}
    >
      <button
        type="button"
        aria-label={label}
        title={label}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className={cx("flex items-center text-[13px] font-medium text-ash-700 transition-colors hover:bg-black/[0.05]", side ? "h-10 w-full gap-2.5 rounded-lg px-1.5" : "h-8 gap-1.5 rounded-full pl-0.5 pr-2", FOCUS)}
      >
        {trigger}
        <ChevronDown className={cx("size-3.5 shrink-0 text-ash-500", side && "ml-auto rotate-180")} aria-hidden="true" />
      </button>
      {open && (
        <div role="menu" aria-label={label} className={cx(POPUP, side ? "inset-x-0 bottom-full mb-1.5" : "right-0 top-full mt-1.5 w-52")}>
          {heading && <div className="mb-1 border-b border-line-light px-2.5 pb-2 pt-1.5">{heading}</div>}
          {items.map((item) => (
            <button
              key={item.label}
              type="button"
              role="menuitem"
              onClick={() => {
                setOpen(false);
                item.onSelect();
              }}
              className="flex w-full items-center gap-2.5 rounded-md px-2.5 py-2 text-left text-sm text-ash-700 hover:bg-black/[0.05] hover:text-ash-900 focus-visible:bg-black/[0.05] focus-visible:outline-none [&_svg]:size-4"
            >
              {item.icon}
              {item.label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

export function Dialog({ title, lead, close, children, footer, wide }: { title: string; lead?: ReactNode; close: () => void; children: ReactNode; footer?: ReactNode; /** Room for a long text or a table. */ wide?: boolean }) {
  const t = useT();
  const panel = useRef<HTMLElement>(null);
  const latest = useRef(close);
  latest.current = close;

  useEffect(() => {
    const before = document.activeElement as HTMLElement | null;
    panel.current?.focus();
    const escape = (event: globalThis.KeyboardEvent) => {
      if (event.key === "Escape") latest.current();
    };
    document.addEventListener("keydown", escape);
    return () => {
      document.removeEventListener("keydown", escape);
      before?.focus();
    };
  }, []);

  /** Keeps the Tab key inside the dialog. */
  function trap(event: KeyboardEvent<HTMLElement>) {
    if (event.key !== "Tab") return;
    const items = panel.current?.querySelectorAll<HTMLElement>("button:not(:disabled), input:not(:disabled), textarea:not(:disabled)");
    const first = items?.[0];
    const last = items?.[items.length - 1];
    if (!first || !last) return;
    const at = document.activeElement;
    if (event.shiftKey && (at === first || at === panel.current)) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && at === last) {
      event.preventDefault();
      first.focus();
    }
  }

  return (
    <div
      className="fixed inset-0 z-40 flex items-center justify-center overflow-y-auto bg-ash-900/25 p-6 backdrop-blur-[2px]"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) close();
      }}
    >
      <section ref={panel} role="dialog" aria-modal="true" aria-label={title} tabIndex={-1} onKeyDown={trap} className={cx("my-auto w-full animate-pop rounded-2xl border border-line-light bg-white shadow-2xl shadow-black/15 outline-none", wide ? "max-w-2xl" : "max-w-md")}>
        <header className="flex items-center gap-3 px-6 pt-5">
          {lead}
          <h2 className="min-w-0 flex-1 truncate font-display text-lg font-semibold tracking-tight">{title}</h2>
          <IconButton label={t("关闭", "Close")} onClick={close} className="-mr-2">
            <X aria-hidden="true" />
          </IconButton>
        </header>
        <div className="px-6 pb-6 pt-4">{children}</div>
        {footer && <footer className="flex items-center justify-end gap-2 rounded-b-2xl border-t border-line-light bg-ash-100 px-6 py-3.5">{footer}</footer>}
      </section>
    </div>
  );
}

export type Notice = { message: string; error: boolean };

export function Toast({ notice, close }: { notice: Notice; close: () => void }) {
  const t = useT();
  return (
    <div className="pointer-events-none fixed inset-x-0 bottom-6 z-50 flex justify-center px-6">
      <div role={notice.error ? "alert" : "status"} className="pointer-events-auto flex max-w-lg animate-fade-up items-start gap-2.5 rounded-xl bg-ash-900 py-2.5 pl-3.5 pr-2 text-sm text-white shadow-xl shadow-black/20">
        {notice.error ? <TriangleAlert className="mt-0.5 size-4 shrink-0 text-warning" aria-hidden="true" /> : <CircleCheck className="mt-0.5 size-4 shrink-0 text-success" aria-hidden="true" />}
        <span className="selectable min-w-0 flex-1 leading-5">{notice.message}</span>
        <button type="button" aria-label={t("关闭提示", "Dismiss")} onClick={close} className={cx("flex size-5 shrink-0 items-center justify-center rounded text-white/60 hover:text-white", FOCUS)}>
          <X className="size-3.5" aria-hidden="true" />
        </button>
      </div>
    </div>
  );
}
