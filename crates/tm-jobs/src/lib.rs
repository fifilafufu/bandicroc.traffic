//! Background job runner: one worker thread, progress events, cancellation, and panics turned
//! into translatable errors.
//!
//! Heavy work (OSM import, model runs) never runs on the UI thread. Jobs are queued and run one
//! at a time on a dedicated worker thread (a job may use a rayon pool internally). Each job
//! reports progress, checks its cancellation token, and returns a short summary [`Message`];
//! large results go into shared application state, not into the event. A panic inside a job is
//! caught, logged and reported as [`Outcome::Crashed`]; the worker keeps running.

use serde::Serialize;
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};
use tm_msg::Message;

pub type JobId = u64;

/// Minimum time between two progress events for one job (the final 100% is always sent).
const PROGRESS_INTERVAL: Duration = Duration::from_millis(50);

/// Why a job did not complete normally.
#[derive(Debug)]
pub enum JobError {
    /// The job saw its cancellation token and stopped early.
    Cancelled,
    /// An expected failure the user can understand, e.g. "the OSM file has no roads".
    Failed(Message),
}

/// How a job ended, as reported to the UI.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Outcome {
    Completed {
        summary: Message,
    },
    Cancelled,
    Failed {
        error: Message,
    },
    /// The job panicked (a bug). Details are in the log; the app keeps running.
    Crashed {
        error: Message,
    },
}

/// Events sent to the UI.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum JobEvent {
    Started {
        id: JobId,
        kind: String,
    },
    Progress {
        id: JobId,
        /// 0.0 to 1.0.
        fraction: f32,
        message: Option<Message>,
    },
    Finished {
        id: JobId,
        kind: String,
        outcome: Outcome,
    },
}

pub type EventSink = Arc<dyn Fn(JobEvent) + Send + Sync>;

/// Handed to a running job: progress reporting and cancellation checks.
pub struct JobContext {
    id: JobId,
    cancel: Arc<AtomicBool>,
    sink: EventSink,
    last_progress: Mutex<Option<Instant>>,
}

impl JobContext {
    pub fn id(&self) -> JobId {
        self.id
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// Call regularly inside loops: `ctx.check_cancelled()?;`
    pub fn check_cancelled(&self) -> Result<(), JobError> {
        if self.is_cancelled() { Err(JobError::Cancelled) } else { Ok(()) }
    }

    /// Reports progress (clamped to 0..1). Throttled so a tight loop cannot flood the UI.
    pub fn progress(&self, fraction: f32, message: Option<Message>) {
        let fraction = fraction.clamp(0.0, 1.0);
        let mut last = self.last_progress.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Instant::now();
        let due = last.is_none_or(|t| now.duration_since(t) >= PROGRESS_INTERVAL) || fraction >= 1.0;
        if due {
            *last = Some(now);
            (self.sink)(JobEvent::Progress { id: self.id, fraction, message });
        }
    }
}

type Work = Box<dyn FnOnce(&JobContext) -> Result<Message, JobError> + Send>;

struct Queued {
    id: JobId,
    kind: String,
    cancel: Arc<AtomicBool>,
    work: Work,
}

/// Queues jobs and runs them one at a time on a background thread.
pub struct JobRunner {
    queue: Sender<Queued>,
    /// Cancellation tokens of queued and running jobs, with their kind.
    active: Arc<ActiveJobs>,
    next_id: AtomicU64,
}

impl JobRunner {
    pub fn new(sink: EventSink) -> Self {
        let (queue, inbox) = channel::<Queued>();
        let active: Arc<ActiveJobs> = Arc::default();
        let worker_active = Arc::clone(&active);

        thread::Builder::new()
            .name("sim-worker".into())
            .spawn(move || {
                // Ends when the runner (the only sender) is dropped.
                for job in inbox {
                    run_one(job, &sink, &worker_active);
                }
            })
            .expect("failed to start the background worker thread");

        Self { queue, active, next_id: AtomicU64::new(1) }
    }

    /// Queues a job. With `supersede`, queued and running jobs of the same kind are cancelled
    /// first, so a newer edit replaces an older calculation.
    pub fn submit<F>(&self, kind: &str, supersede: bool, work: F) -> JobId
    where
        F: FnOnce(&JobContext) -> Result<Message, JobError> + Send + 'static,
    {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut active = self.active.lock().unwrap_or_else(PoisonError::into_inner);
            if supersede {
                for (k, token) in active.values() {
                    if k == kind {
                        token.store(true, Ordering::Relaxed);
                    }
                }
            }
            active.insert(id, (kind.to_owned(), Arc::clone(&cancel)));
        }
        let job = Queued { id, kind: kind.to_owned(), cancel, work: Box::new(work) };
        if self.queue.send(job).is_err() {
            log::error!("background worker is not running; job {id} ({kind}) was dropped");
        }
        id
    }

    /// Asks a queued or running job to stop. Returns false if the job is unknown or finished.
    pub fn cancel(&self, id: JobId) -> bool {
        let active = self.active.lock().unwrap_or_else(PoisonError::into_inner);
        match active.get(&id) {
            Some((_, token)) => {
                token.store(true, Ordering::Relaxed);
                true
            }
            None => false,
        }
    }
}

type ActiveJobs = Mutex<HashMap<JobId, (String, Arc<AtomicBool>)>>;

fn run_one(job: Queued, sink: &EventSink, active: &ActiveJobs) {
    let Queued { id, kind, cancel, work } = job;

    let outcome = if cancel.load(Ordering::Relaxed) {
        // Cancelled (or superseded) while still waiting in the queue.
        Outcome::Cancelled
    } else {
        sink(JobEvent::Started { id, kind: kind.clone() });
        let ctx = JobContext { id, cancel, sink: Arc::clone(sink), last_progress: Mutex::new(None) };
        match catch_unwind(AssertUnwindSafe(|| work(&ctx))) {
            Ok(Ok(summary)) => Outcome::Completed { summary },
            Ok(Err(JobError::Cancelled)) => Outcome::Cancelled,
            Ok(Err(JobError::Failed(error))) => {
                log::warn!("job {id} ({kind}) failed: {}", error.key);
                Outcome::Failed { error }
            }
            Err(payload) => {
                let detail = payload
                    .downcast_ref::<&str>()
                    .map(|s| (*s).to_owned())
                    .or_else(|| payload.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "unknown panic payload".to_owned());
                log::error!("job {id} ({kind}) crashed: {detail}");
                Outcome::Crashed { error: Message::new("error.internal") }
            }
        }
    };
    // Forget the job before announcing the end, so cancel() on a finished job reliably returns false.
    active.lock().unwrap_or_else(PoisonError::into_inner).remove(&id);
    sink(JobEvent::Finished { id, kind, outcome });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::Receiver;

    fn runner() -> (JobRunner, Receiver<JobEvent>) {
        let (tx, rx) = channel();
        let tx = Mutex::new(tx);
        let sink: EventSink = Arc::new(move |e| {
            let _ = tx.lock().unwrap().send(e);
        });
        (JobRunner::new(sink), rx)
    }

    /// Collects events until job `id` finishes.
    fn wait_for(rx: &Receiver<JobEvent>, id: JobId) -> Vec<JobEvent> {
        let mut events = Vec::new();
        loop {
            let e = rx.recv_timeout(Duration::from_secs(5)).expect("job did not finish in time");
            let done = matches!(&e, JobEvent::Finished { id: done, .. } if *done == id);
            events.push(e);
            if done {
                return events;
            }
        }
    }

    fn outcome(events: &[JobEvent]) -> &Outcome {
        match events.last() {
            Some(JobEvent::Finished { outcome, .. }) => outcome,
            other => panic!("last event is not Finished: {other:?}"),
        }
    }

    #[test]
    fn completes_with_progress_and_summary() {
        let (runner, rx) = runner();
        let id = runner.submit("demo", false, |ctx| {
            for i in 1..=4 {
                ctx.progress(i as f32 / 4.0, None);
                thread::sleep(Duration::from_millis(60));
            }
            Ok(Message::new("test.done"))
        });
        let events = wait_for(&rx, id);
        assert!(matches!(events[0], JobEvent::Started { .. }));
        let fractions: Vec<f32> = events
            .iter()
            .filter_map(|e| match e {
                JobEvent::Progress { fraction, .. } => Some(*fraction),
                _ => None,
            })
            .collect();
        assert!(fractions.windows(2).all(|w| w[0] <= w[1]), "progress goes forward: {fractions:?}");
        assert_eq!(fractions.last(), Some(&1.0));
        assert_eq!(outcome(&events), &Outcome::Completed { summary: Message::new("test.done") });
    }

    #[test]
    fn throttles_progress_but_always_sends_completion() {
        let (runner, rx) = runner();
        let id = runner.submit("demo", false, |ctx| {
            for i in 0..=10_000 {
                ctx.progress(i as f32 / 10_000.0, None);
            }
            Ok(Message::new("test.done"))
        });
        let events = wait_for(&rx, id);
        let progress = events.iter().filter(|e| matches!(e, JobEvent::Progress { .. })).count();
        assert!(progress < 50, "a tight loop must not flood the UI ({progress} events)");
        assert!(events.iter().any(|e| matches!(e, JobEvent::Progress { fraction, .. } if *fraction == 1.0)));
    }

    #[test]
    fn cancel_stops_a_running_job() {
        let (runner, rx) = runner();
        let id = runner.submit("demo", false, |ctx| {
            for _ in 0..500 {
                ctx.check_cancelled()?;
                thread::sleep(Duration::from_millis(10));
            }
            Ok(Message::new("test.done"))
        });
        thread::sleep(Duration::from_millis(50));
        assert!(runner.cancel(id));
        let started = Instant::now();
        let events = wait_for(&rx, id);
        assert_eq!(outcome(&events), &Outcome::Cancelled);
        assert!(started.elapsed() < Duration::from_secs(1), "cancel takes effect quickly");
        assert!(!runner.cancel(id), "a finished job cannot be cancelled again");
    }

    #[test]
    fn expected_failures_are_reported_as_messages() {
        let (runner, rx) = runner();
        let id = runner.submit("demo", false, |_| Err(JobError::Failed(Message::new("test.no_roads"))));
        let events = wait_for(&rx, id);
        assert_eq!(outcome(&events), &Outcome::Failed { error: Message::new("test.no_roads") });
    }

    #[test]
    fn a_panic_is_caught_and_the_worker_keeps_running() {
        let (runner, rx) = runner();
        let crash = runner.submit("demo", false, |_| panic!("deliberate test panic"));
        let events = wait_for(&rx, crash);
        assert_eq!(outcome(&events), &Outcome::Crashed { error: Message::new("error.internal") });

        let next = runner.submit("demo", false, |_| Ok(Message::new("test.done")));
        let events = wait_for(&rx, next);
        assert_eq!(outcome(&events), &Outcome::Completed { summary: Message::new("test.done") });
    }

    #[test]
    fn a_newer_job_supersedes_older_jobs_of_the_same_kind() {
        let (runner, rx) = runner();
        let slow = |ctx: &JobContext| {
            for _ in 0..500 {
                ctx.check_cancelled()?;
                thread::sleep(Duration::from_millis(10));
            }
            Ok(Message::new("test.done"))
        };
        let first = runner.submit("model", false, slow);
        let queued = runner.submit("model", false, slow);
        let other_kind = runner.submit("import", false, |_| Ok(Message::new("test.done")));
        thread::sleep(Duration::from_millis(50));
        let latest = runner.submit("model", true, |_| Ok(Message::new("test.latest")));

        let events = wait_for(&rx, latest);
        let outcome_of = |id: JobId| {
            events.iter().find_map(|e| match e {
                JobEvent::Finished { id: done, outcome, .. } if *done == id => Some(outcome.clone()),
                _ => None,
            })
        };
        assert_eq!(outcome_of(first), Some(Outcome::Cancelled));
        assert_eq!(outcome_of(queued), Some(Outcome::Cancelled));
        assert_eq!(outcome_of(other_kind), Some(Outcome::Completed { summary: Message::new("test.done") }));
        assert_eq!(outcome_of(latest), Some(Outcome::Completed { summary: Message::new("test.latest") }));
    }

    #[test]
    fn events_serialise_to_the_shape_the_ui_expects() {
        let event = JobEvent::Finished { id: 7, kind: "demo".into(), outcome: Outcome::Cancelled };
        assert_eq!(
            serde_json::to_value(&event).unwrap(),
            serde_json::json!({ "type": "finished", "id": 7, "kind": "demo", "outcome": { "type": "cancelled" } })
        );
    }
}
