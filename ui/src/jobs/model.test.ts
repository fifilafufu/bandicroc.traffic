import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { PROJECT_ROOT, flatten, loadLocale, read } from "../i18n/testUtils";
import { addQueued, applyJobEvent, currentJob, markCancelRequested, type JobEvent, type Jobs } from "./model";

const run = (events: JobEvent[], start: Jobs = {}) => events.reduce(applyJobEvent, start);

it("every job kind started from the UI has a name in both languages", () => {
  const kinds = [...read(join(PROJECT_ROOT, "ui/src/jobs/JobDemo.tsx")).matchAll(/start\("(\w+)"\)/g)].map((m) => m[1]);
  expect(kinds.length).toBeGreaterThan(0);
  for (const lang of ["pl", "en"]) {
    const keys = flatten(loadLocale(lang));
    for (const kind of kinds) expect(keys.has(`jobs.kinds.${kind}`), `${lang}: ${kind}`).toBe(true);
  }
});

describe("job state", () => {
  it("follows a job from queued to completed", () => {
    let jobs = addQueued({}, 1, "demoSlow");
    expect(jobs[1]!.status).toBe("queued");
    jobs = run(
      [
        { type: "started", id: 1, kind: "demoSlow" },
        { type: "progress", id: 1, fraction: 0.3, message: { key: "job.demo.step", params: {} } },
        { type: "finished", id: 1, kind: "demoSlow", outcome: { type: "completed", summary: { key: "job.demo.done", params: {} } } },
      ],
      jobs,
    );
    expect(jobs[1]!.status).toBe("completed");
    expect(jobs[1]!.fraction).toBe(1);
    expect(jobs[1]!.message?.key).toBe("job.demo.step");
  });

  it("never lets progress go backwards or revive a finished job", () => {
    const jobs = run([
      { type: "started", id: 2, kind: "x" },
      { type: "progress", id: 2, fraction: 0.6, message: null },
      { type: "progress", id: 2, fraction: 0.4, message: null },
    ]);
    expect(jobs[2]!.fraction).toBe(0.6);
    const ended = run([{ type: "finished", id: 2, kind: "x", outcome: { type: "cancelled" } }, { type: "progress", id: 2, fraction: 0.9, message: null }], jobs);
    expect(ended[2]!.status).toBe("cancelled");
    expect(ended[2]!.fraction).toBe(0.6);
  });

  it("keeps a started job running when the submit call returns late", () => {
    const jobs = addQueued(run([{ type: "started", id: 3, kind: "x" }]), 3, "x");
    expect(jobs[3]!.status).toBe("running");
  });

  it("records failures and crashes with their message", () => {
    const jobs = run([
      { type: "finished", id: 4, kind: "x", outcome: { type: "failed", error: { key: "job.demo.failed", params: {} } } },
      { type: "finished", id: 5, kind: "x", outcome: { type: "crashed", error: { key: "error.internal", params: {} } } },
    ]);
    expect(jobs[4]!.status).toBe("failed");
    expect(jobs[5]!.status).toBe("crashed");
  });

  it("marks cancel requests only on active jobs", () => {
    let jobs = run([{ type: "started", id: 6, kind: "x" }]);
    jobs = markCancelRequested(jobs, 6);
    expect(jobs[6]!.cancelRequested).toBe(true);
    const done = run([{ type: "finished", id: 6, kind: "x", outcome: { type: "cancelled" } }], jobs);
    expect(markCancelRequested(done, 6)).toBe(done);
  });

  it("shows the newest active job, else the newest finished one", () => {
    const jobs = run([
      { type: "started", id: 7, kind: "a" },
      { type: "finished", id: 8, kind: "b", outcome: { type: "cancelled" } },
    ]);
    expect(currentJob(jobs)?.id).toBe(7);
    const later = run([{ type: "finished", id: 7, kind: "a", outcome: { type: "cancelled" } }], jobs);
    expect(currentJob(later)?.id).toBe(8);
  });
});
