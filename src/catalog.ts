/** How each tool is installed, as its maker documents it. */

export type System = "mac" | "windows" | "linux";

const agent = navigator.userAgent;
export const SYSTEM: System = /Windows/i.test(agent) ? "windows" : /Mac/i.test(agent) ? "mac" : "linux";

type Recipe = {
  /** The command for macOS and Linux. */
  unix?: string;
  /** The command for Windows PowerShell, when it differs. */
  windows?: string;
  /** What has to be on the computer first. */
  needs?: [zh: string, en: string];
};

const NODE: Recipe["needs"] = ["需要先安装 Node.js", "Needs Node.js"];

const RECIPES: Record<string, Recipe> = {
  claude: { unix: "curl -fsSL https://claude.ai/install.sh | bash", windows: "npm install -g @anthropic-ai/claude-code" },
  codex: { unix: "curl -fsSL https://chatgpt.com/codex/install.sh | sh", windows: "irm https://chatgpt.com/codex/install.ps1 | iex" },
  gemini: { unix: "npm install -g @google/gemini-cli", needs: NODE },
  opencode: { unix: "curl -fsSL https://opencode.ai/install | bash", windows: "npm install -g opencode-ai" },
  openclaw: { unix: "curl -fsSL https://openclaw.ai/install.sh | bash" },
  hermes: { unix: "curl -fsSL https://hermes-agent.nousresearch.com/install.sh | bash", windows: "irm https://raw.githubusercontent.com/NousResearch/hermes-agent/main/scripts/install.ps1 | iex" },
  grokbuild: { unix: "curl -fsSL https://x.ai/cli/install.sh | bash", windows: "irm https://x.ai/cli/install.ps1 | iex" },
  pi: { unix: "npm install -g --ignore-scripts @earendil-works/pi-coding-agent", needs: ["需要 Node.js 22.19 或更高版本", "Needs Node.js 22.19 or later"] },
  omp: { unix: "curl -fsSL https://omp.sh/install | sh", windows: "irm https://omp.sh/install.ps1 | iex" },
  dsh: { unix: "npm install -g @deepseek-ai/dsh", needs: NODE },
  mcode: { unix: "curl -fsSL https://filecdn.minimax.chat/public/install.sh | bash", windows: "irm https://filecdn.minimax.chat/public/install.ps1 | iex" },
  kimi: { unix: "curl -fsSL https://code.kimi.com/kimi-code/install.sh | bash", windows: "irm https://code.kimi.com/kimi-code/install.ps1 | iex" },
  agy: { unix: "curl -fsSL https://antigravity.google/cli/install.sh | bash", windows: "irm https://antigravity.google/cli/install.ps1 | iex" },
  copilot: { unix: "npm install -g @github/copilot", needs: ["需要 Node.js 22 或更高版本", "Needs Node.js 22 or later"] },
  codebuddy: { unix: "npm install -g @tencent-ai/codebuddy-code", needs: NODE },
};

/** The command that installs a tool on this computer. Missing for desktop apps, which come as installers. */
export function recipe(id: string): { command: string; needs?: [string, string] } | undefined {
  const row = RECIPES[id];
  if (!row) return;
  const command = SYSTEM === "windows" ? (row.windows ?? row.unix) : row.unix;
  // A command that starts with npm needs Node.js, whichever system picked it.
  return command ? { command, needs: row.needs ?? (command.startsWith("npm ") ? NODE : undefined) } : undefined;
}

/** How a conversation is continued from a terminal. */
export function resumeCommand(tool: string, id: string): string | undefined {
  if (tool === "claude") return `claude --resume ${id}`;
  if (tool === "gemini") return `gemini --resume ${id}`;
  if (tool === "codex") return `codex resume ${id}`;
}
