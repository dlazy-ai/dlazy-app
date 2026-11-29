import type { Tool } from "./api";
import antigravity from "./assets/icons/antigravity.svg";
import claudeApp from "./assets/icons/claude-color.svg";
import claude from "./assets/icons/claudecode-color.svg";
import codex from "./assets/icons/codex-color.svg";
import deepseek from "./assets/icons/deepseek-color.svg";
import gemini from "./assets/icons/geminicli-color.svg";
import copilot from "./assets/icons/githubcopilot.svg";
import grok from "./assets/icons/grok.svg";
import hermes from "./assets/icons/hermes.png";
import kimi from "./assets/icons/kimi-color.svg";
import minimax from "./assets/icons/minimax-color.svg";
import openai from "./assets/icons/openai.svg";
import openclaw from "./assets/icons/openclaw-color.svg";
import opencode from "./assets/icons/opencode.svg";
import tencent from "./assets/icons/tencent.svg";
import zhipu from "./assets/icons/zhipu-color.svg";
import { cx } from "./ui";

const ICONS: Record<string, string> = {
  claude,
  "claude-desktop": claudeApp,
  codex,
  chatgpt: openai,
  gemini,
  opencode,
  openclaw,
  hermes,
  grokbuild: grok,
  dsh: deepseek,
  mcode: minimax,
  kimi,
  agy: antigravity,
  copilot,
  codebuddy: tencent,
  workbuddy: tencent,
  zcode: zhipu,
};

/** The tool's brand mark, or its initials when there is none. */
export function ToolIcon({ tool, faded, small }: { tool: Pick<Tool, "id" | "name">; faded?: boolean; small?: boolean }) {
  const src = ICONS[tool.id];
  const words = tool.name.split(" ");
  const initials = words.length > 1 ? words.map((word) => word[0]).join("").slice(0, 3) : tool.name.slice(0, 2);
  return (
    <span className={cx("flex shrink-0 items-center justify-center border border-line-light bg-white", small ? "size-7 rounded-lg" : "size-10 rounded-xl", faded && "opacity-60 grayscale")}>
      {src ? <img src={src} alt="" className={small ? "size-4" : "size-5"} /> : <span className="font-display text-xs font-bold text-ash-600">{initials}</span>}
    </span>
  );
}

export function Logo() {
  return (
    <>
      <img src="/dlazy.svg" width={28} height={28} alt="" className="size-7 shrink-0" />
      <span className="sr-only">dlazy</span>
      <svg viewBox="0 0 89 32" className="h-6 w-auto shrink-0 text-ash-900 max-[720px]:hidden" aria-hidden="true">
        <g transform="translate(4 0) skewX(-8)" fill="currentColor" fillRule="evenodd">
          <path d="M0 3h6.5C13 3 17 7.2 17 13.5S13 24 6.5 24H0V3Zm5 4.5v12h1.5c3.5 0 5.5-2.2 5.5-6s-2-6-5.5-6H5Z" />
          <path d="M22 3h5v21h-5V3Z" />
          <path d="M43 9h5v15h-5v-1.6a6.4 6.4 0 0 1-4.7 1.9c-4.3 0-7.3-3.2-7.3-7.8s3-7.8 7.3-7.8a6.4 6.4 0 0 1 4.7 1.9V9Zm-3.4 4a3.5 3.5 0 0 0 0 7 3.5 3.5 0 0 0 0-7Z" />
          <path d="M52 9h14v3.8l-7.6 7H66V24H52v-3.8l7.6-7H52V9Z" />
          <path d="M69 9h5.4l3.4 8.5L81 9h5.3l-6.9 16H74l1.2-2.7L69 9Z" />
          <path d="M73.2 27h5.4l-1.3 3h-5.4l1.3-3Z" className="fill-primary" />
        </g>
      </svg>
    </>
  );
}
