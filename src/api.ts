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
};
/** The signed-in member's requests in the active team over the last day, and the team balance. */
export type Activity = { requests: number; failed: number; cost: number; tokens: number; last_at: string | null; last_model: string | null; balance: number | null };
export type Model = { id: string; name: string | null };

export const rpc = <T,>(command: string, args?: Record<string, unknown>) => invoke<T>(command, args);

/** Only the user's own working keys can be written into a tool. */
export const usable = (key: Key) => key.enabled && !key.expired && key.is_mine;

export const signedOut = (message: string) => message === "登录已过期，请重新登录" || message === "请先登录";
