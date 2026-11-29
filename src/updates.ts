import { useSyncExternalStore } from "react";
import { rpc } from "./api";

/** What the app knows about a newer version. */
export type Status = {
  current: string;
  /** Set when a newer version is out. */
  latest: string | null;
  /** This copy can replace itself. Otherwise the download page has the installer. */
  installable: boolean;
  size: number;
  /** The installer is already on this computer. */
  ready: boolean;
  /** An earlier update to this version did not finish, so it is no longer tried unasked. */
  paused: boolean;
  reason: string | null;
};

type State = {
  /** `none` and `error` are the answers to a check the user asked for. */
  phase: "idle" | "checking" | "none" | "error";
  status?: Status;
  /** Why the check or the installation failed, as the app said it. */
  error?: string;
  install: "idle" | "downloading" | "installing";
  received: number;
  total: number;
};

let state: State = { phase: "idle", install: "idle", received: 0, total: 0 };
const listeners = new Set<() => void>();

function set(next: Partial<State>) {
  state = { ...state, ...next };
  listeners.forEach((listener) => listener());
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

// The app looks for a newer version on its own and says so when it finds one.
window.addEventListener("dlazy:update", (event) => set({ status: (event as CustomEvent<Status>).detail }));
window.addEventListener("dlazy:update-progress", (event) => {
  const { received, total } = (event as CustomEvent<{ received: number; total: number }>).detail;
  set({ received, total });
});

/** Asks whether a newer version is out. `quiet` keeps the answer "none" and failures to itself. */
export async function checkUpdate(quiet = false) {
  if (state.phase === "checking" || state.install !== "idle") return;
  if (!quiet) set({ phase: "checking", error: undefined });
  try {
    const status = await rpc<Status>("check_update");
    set(quiet ? { status } : { status, phase: status.latest ? "idle" : "none" });
  } catch (reason) {
    if (!quiet) set({ phase: "error", error: String(reason) });
  }
}

/** Downloads the newer version when it is not here yet and restarts into it. */
export async function installUpdate() {
  if (state.install !== "idle") return;
  set({ install: state.status?.ready ? "installing" : "downloading", received: 0, total: state.status?.size ?? 0, phase: "idle", error: undefined });
  try {
    // The app quits when this works, so only a failure comes back.
    await rpc("install_update");
    set({ install: "installing" });
  } catch (reason) {
    set({ install: "idle", phase: "error", error: String(reason) });
    void checkUpdate(true);
  }
}

export function useUpdate() {
  return useSyncExternalStore(subscribe, () => state);
}
