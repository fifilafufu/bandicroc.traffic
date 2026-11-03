//! Demo jobs for testing the background job system (step 0.5). They are only shown in the UI in
//! dev mode and are removed in step G3 (release) once real jobs (import, model runs) exist.

use std::thread;
use std::time::Duration;
use tm_jobs::{JobContext, JobError};
use tm_msg::Message;

const SLOW_STEPS: u32 = 100;
const SLOW_STEP: Duration = Duration::from_millis(100);

/// About 10 seconds of "work" in 100 steps, with progress and cancellation.
pub fn slow(ctx: &JobContext) -> Result<Message, JobError> {
    for step in 1..=SLOW_STEPS {
        ctx.check_cancelled()?;
        thread::sleep(SLOW_STEP);
        ctx.progress(
            step as f32 / SLOW_STEPS as f32,
            Some(Message::new("job.demo.step").num("step", step.into()).num("total", SLOW_STEPS.into())),
        );
    }
    Ok(Message::new("job.demo.done").num("seconds", (SLOW_STEPS as f64) * SLOW_STEP.as_secs_f64()))
}

/// An expected, understandable failure (like a broken input file).
pub fn fail(ctx: &JobContext) -> Result<Message, JobError> {
    for step in 1..=10 {
        ctx.check_cancelled()?;
        thread::sleep(SLOW_STEP);
        ctx.progress(step as f32 / 20.0, None);
    }
    Err(JobError::Failed(Message::new("job.demo.failed")))
}

/// A bug: the job panics halfway. The runner catches it and the app keeps running.
pub fn crash(ctx: &JobContext) -> Result<Message, JobError> {
    for step in 1..=10 {
        ctx.check_cancelled()?;
        thread::sleep(SLOW_STEP);
        ctx.progress(step as f32 / 20.0, None);
    }
    panic!("deliberate demo crash (step 0.5 test)");
}
