import { useEffect, useSyncExternalStore } from "react";
import { rpc, type Chat } from "./api";

/** The conversations on this computer, read once and shared by the pages that show them. */
type State = { chats?: Chat[]; error?: string; loading: boolean };

let state: State = { loading: false };
const listeners = new Set<() => void>();

function set(next: State) {
  state = next;
  listeners.forEach((listener) => listener());
}

/** Reads the conversations again. A read already under way is not started twice. */
export async function reloadChats() {
  if (state.loading) return;
  set({ ...state, error: undefined, loading: true });
  try {
    set({ chats: await rpc<Chat[]>("scan_sessions"), loading: false });
  } catch (error) {
    set({ chats: state.chats, error: String(error), loading: false });
  }
}

const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};

export function useChats() {
  const current = useSyncExternalStore(subscribe, () => state);
  useEffect(() => {
    if (!state.chats && !state.error) void reloadChats();
  }, []);
  return current;
}
