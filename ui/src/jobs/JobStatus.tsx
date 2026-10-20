import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { formatPercent } from "../i18n/format";
import { isLanguage } from "../i18n/language";
import { translateMessage } from "../i18n/message";
import { currentJob, isActive, type JobState } from "./model";
import { cancelJob, useJobs } from "./store";

/** How long the result of a finished job stays visible in the status bar. */
const RESULT_VISIBLE_MS = 6000;

/** Status-bar indicator: the running job with progress and Cancel, then briefly its result. */
export function JobStatus() {
  const { t, i18n } = useTranslation();
  const lang = isLanguage(i18n.language) ? i18n.language : "en";
  const job = currentJob(useJobs());
  const [hiddenId, setHiddenId] = useState<number | null>(null);

  useEffect(() => {
    if (!job || isActive(job)) return;
    const timer = window.setTimeout(() => setHiddenId(job.id), RESULT_VISIBLE_MS);
    return () => window.clearTimeout(timer);
  }, [job?.id, job?.status]);

  if (!job || hiddenId === job.id) return null;
  const name = t(`jobs.kinds.${job.kind}`);

  if (isActive(job)) {
    const percent = Math.round(job.fraction * 100);
    return (
      <div className="job-status">
        <span className="job-name">{name}</span>
        <div
          className="job-progress"
          role="progressbar"
          aria-label={t("jobs.progressLabel", { name })}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={percent}
        >
          <div className="job-progress-fill" style={{ width: `${percent}%` }} />
        </div>
        <span className="job-percent">{formatPercent(job.fraction, lang)}</span>
        {job.message && <span className="job-message">{translateMessage(t, lang, job.message)}</span>}
        <button type="button" className="job-cancel" disabled={job.cancelRequested} onClick={() => cancelJob(job.id)}>
          {job.cancelRequested ? t("jobs.cancelling") : t("jobs.cancel")}
        </button>
      </div>
    );
  }

  return (
    <div className="job-status" role="status">
      <span className="job-result">{resultText(job, t, lang)}</span>
    </div>
  );
}

function resultText(job: JobState, t: ReturnType<typeof useTranslation>["t"], lang: "pl" | "en"): string {
  switch (job.outcome?.type) {
    case "completed":
      return `✓ ${translateMessage(t, lang, job.outcome.summary)}`;
    case "cancelled":
      return t("jobs.cancelled");
    default:
      return `⚠ ${t("jobs.failedShort")}`;
  }
}
