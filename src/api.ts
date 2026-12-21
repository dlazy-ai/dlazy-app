import { invoke } from "@tauri-apps/api/core";

export type Org = { id: string; name: string; role: string };
export type Session = { user: { name: string }; org: Org | null; orgs: Org[] };
export type Key = { id: string; name: string; key_prefix: string; key_last4: string; enabled: boolean; expired: boolean; is_mine: boolean };
export type Applied = { key_name: string; team_name: string; model: string | null; conflict: boolean };
export type Tool = {
  id: string;
  name: string;
  vendor: string;
  /** Missing when dlazy cannot configure the tool. */
  protocol: string | null;
  /** The tool gets dlazy's model list written into its configuration. */
  catalog: boolean;
  /** The model can only be chosen inside the tool. */
  select_in_tool: boolean;
  /** The tool whose configuration this one reads, e.g. ChatGPT Desktop reads Codex CLI's. */
  shares: string | null;
  desktop: boolean;
  installed: boolean;
  config_error: string | null;
  applied: Applied | null;
  /** dlazy's MCP server (web search, web pages, pictures) can be added with the connection. */
  mcp: boolean;
};
/** The signed-in member's requests in the active team over the last day, and the team balance. */
export type Activity = { requests: number; failed: number; cost: number; tokens: number; last_at: string | null; last_model: string | null; balance: number | null };
export type Model = { id: string; name: string | null };

/** A command-line tool found on this computer. `version` is empty when the program did not say. */
export type Installed = { id: string; path: string; version: string };

/** Tokens one model used in one conversation during one hour. `hour` counts hours since 1970. */
export type Slice = { hour: number; model: string; input: number; output: number; cache_read: number; cache_write: number; requests: number };
/** A conversation a coding tool keeps on this computer. Times are milliseconds since 1970. */
export type Chat = { tool: string; id: string; title: string; project: string; created: number; updated: number; path: string; messages: number; size: number; model: string; usage: Slice[]; child: boolean };
export type Transcript = { messages: { role: "user" | "assistant"; text: string; time: number; tools: string[] }[]; truncated: boolean };
/** Where a search found its words inside a conversation. */
export type Hit = { path: string; before: string; found: string; after: string };
export type Trashed = { key: string; tool: string; id: string; title: string; project: string; original: string; deleted: number; size: number };

export type Prompt = { id: string; name: string; content: string; updated: number };
/** The instruction file of one tool. */
export type Target = { tool: string; path: string; exists: boolean; content: string };
export type Prompts = { prompts: Prompt[]; targets: Target[] };

export type Spec = { type: string; command: string; args: string[]; env: Record<string, string>; url: string; headers: Record<string, string> };
/** An MCP server and the tools it is switched on in. */
export type Server = Spec & { name: string; stored: boolean; tools: string[] };
export type Mcp = { servers: Server[]; tools: { tool: string; path: string; error: string | null }[] };

/** `states` follows `Skills.places`: `linked` was put there by dlazy, `own` is the tool's own copy. */
export type Skill = { name: string; description: string; stored: boolean; states: ("linked" | "own" | "none")[] };
export type Skills = { skills: Skill[]; places: { id: string; path: string }[]; store: string };

/** The tools the library and the conversation list know, by the id the app uses for them. */
export const AGENT: Record<string, string> = { claude: "Claude Code", codex: "Codex CLI", opencode: "OpenCode", agents: "~/.agents" };

export const rpc = <T,>(command: string, args?: Record<string, unknown>) => invoke<T>(command, args);

/** Only the user's own working keys can be written into a tool. */
export const usable = (key: Key) => key.enabled && !key.expired && key.is_mine;

export const signedOut = (message: string) => message === "登录已过期，请重新登录" || message === "请先登录";
