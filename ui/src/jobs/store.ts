// Live job state: listens to "job" events from Rust, starts and cancels jobs, and turns failed
// or crashed jobs into user-facing error messages.

import { useSyncExternalStore } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { logError } from "../errors/log";
import { showError } from "../errors/store";
import { msg, type Message } from "../i18n/message";
import { addQueued, applyJobEvent, markCancelRequested, type JobEvent, type Jobs } from "./model";

let jobs: Jobs = {};
const listeners = new Set<() => void>();

function set(next: Jobs) {
  if (next === jobs) return;
  jobs = next;
  listeners.forEach((l) => l());
}

type FinishedEvent = Extract<JobEvent, { type: "finished" }>;
const finishedListeners = new Set<(event: FinishedEvent) => void>();

/** Lets other stores react when a job ends (e.g. load the network after an import). */
export function onJobFinished(listener: (event: FinishedEvent) => void): () => void {
  finishedListeners.add(listener);
  return () => finishedListeners.delete(listener);
}

function onEvent(event: JobEvent) {
  set(applyJobEvent(jobs, event));
  if (event.type === "finished") {
    const { outcome } = event;
    if (outcome.type === "failed") showError(outcome.error);
    if (outcome.type === "crashed") showError(outcome.error, true);
    finishedListeners.forEach((l) => l(event));
  }
}

if (isTauri()) {
  listen<JobEvent>("job", (e) => onEvent(e.payload)).catch((e) => logError("could not listen to job events", e));
}

/** Starts a job via a Tauri command that returns the job id. */
export async function startJob(command: string, args: Record<string, unknown>, kind: string): Promise<void> {
  if (!isTauri()) {
    showError(msg("core.unavailable"));
    return;
  }
  try {
    const id = await invoke<number>(command, args);
    set(addQueued(jobs, id, kind));
  } catch (e) {
    // Commands reject with a Message for expected problems; anything else is a bug.
    if (typeof e === "object" && e !== null && "key" in e) showError(e as Message);
    else {
      logError(`starting job ${kind} failed`, e);
      showError(msg("error.internal"), true);
    }
  }
}

export async function cancelJob(id: number): Promise<void> {
  set(markCancelRequested(jobs, id));
  try {
    await invoke<boolean>("cancel_job", { id });
  } catch (e) {
    logError(`cancelling job ${id} failed`, e);
  }
}

export function useJobs(): Jobs {
  return useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => jobs,
  );
}
