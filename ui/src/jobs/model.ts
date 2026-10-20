// Job events from the Rust job runner (crate tm-jobs) and the pure state update for them.

import type { Message } from "../i18n/message";

export type Outcome =
  | { type: "completed"; summary: Message }
  | { type: "cancelled" }
  | { type: "failed"; error: Message }
  | { type: "crashed"; error: Message };

export type JobEvent =
  | { type: "started"; id: number; kind: string }
  | { type: "progress"; id: number; fraction: number; message: Message | null }
  | { type: "finished"; id: number; kind: string; outcome: Outcome };

export type JobStatus = "queued" | "running" | "completed" | "cancelled" | "failed" | "crashed";

export interface JobState {
  id: number;
  kind: string;
  status: JobStatus;
  /** 0 to 1. */
  fraction: number;
  /** Latest progress message, e.g. "step 12 of 100". */
  message?: Message;
  outcome?: Outcome;
  cancelRequested: boolean;
}

export type Jobs = Readonly<Record<number, JobState>>;

export function isActive(job: JobState): boolean {
  return job.status === "queued" || job.status === "running";
}

export function addQueued(jobs: Jobs, id: number, kind: string): Jobs {
  // The started event can arrive before the submit call returns; never move a job backwards.
  if (jobs[id]) return jobs;
  return { ...jobs, [id]: { id, kind, status: "queued", fraction: 0, cancelRequested: false } };
}

export function markCancelRequested(jobs: Jobs, id: number): Jobs {
  const job = jobs[id];
  return job && isActive(job) ? { ...jobs, [id]: { ...job, cancelRequested: true } } : jobs;
}

export function applyJobEvent(jobs: Jobs, event: JobEvent): Jobs {
  const existing: JobState = jobs[event.id] ?? {
    id: event.id,
    kind: event.type === "progress" ? "" : event.kind,
    status: "queued",
    fraction: 0,
    cancelRequested: false,
  };
  switch (event.type) {
    case "started":
      return { ...jobs, [event.id]: { ...existing, kind: event.kind, status: "running" } };
    case "progress":
      if (!isActive(existing)) return jobs; // late progress after the job ended
      return {
        ...jobs,
        [event.id]: {
          ...existing,
          status: "running",
          fraction: Math.max(existing.fraction, event.fraction),
          message: event.message ?? existing.message,
        },
      };
    case "finished":
      return {
        ...jobs,
        [event.id]: {
          ...existing,
          kind: event.kind,
          status: event.outcome.type,
          fraction: event.outcome.type === "completed" ? 1 : existing.fraction,
          outcome: event.outcome,
        },
      };
  }
}

/** The job to show in the status bar: the newest active job, else the newest finished one. */
export function currentJob(jobs: Jobs): JobState | undefined {
  const all = Object.values(jobs).sort((a, b) => b.id - a.id);
  return all.find(isActive) ?? all[0];
}
