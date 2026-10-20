// Errors waiting to be shown to the user, one at a time, in plain language.

import { useSyncExternalStore } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import type { Message } from "../i18n/message";

export interface UserError {
  id: number;
  message: Message;
  /** Unexpected errors (bugs) point to the log file for details. */
  showLogHint: boolean;
}

let queue: readonly UserError[] = [];
let nextId = 1;
let logDir: string | null = null;
const listeners = new Set<() => void>();
const notify = () => listeners.forEach((l) => l());

export function showError(message: Message, showLogHint = false): void {
  queue = [...queue, { id: nextId++, message, showLogHint }];
  notify();
  if (showLogHint && logDir === null && isTauri()) {
    invoke<string | null>("log_dir")
      .then((dir) => {
        logDir = dir;
        notify();
      })
      .catch(() => undefined);
  }
}

export function dismissError(id: number): void {
  queue = queue.filter((e) => e.id !== id);
  notify();
}

const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => listeners.delete(l);
};

export function useCurrentError(): UserError | undefined {
  return useSyncExternalStore(subscribe, () => queue[0]);
}

export function useLogDir(): string | null {
  return useSyncExternalStore(subscribe, () => logDir);
}
