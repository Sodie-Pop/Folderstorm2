//! The network's runtime, whose end does not hold the viewer's exit.
//!
//! Dropped as it is, a tokio runtime waits for every blocking job, without a
//! limit: an object cache written to a slow disk, a name lookup of the system
//! that does not answer. Object caches are written to a temporary file, then
//! renamed: one left behind by the limit is not half written, its region is
//! asked for again at the next visit.

use std::ops::Deref;
use std::time::Duration;
use tokio::runtime::Runtime;

/// What the blocking jobs are given to end.
const LONGEST: Duration = Duration::from_secs(2);

pub(crate) struct NetRuntime(Option<Runtime>);

impl NetRuntime {
    pub(crate) fn new(runtime: Runtime) -> Self {
        Self(Some(runtime))
    }
}

impl Deref for NetRuntime {
    type Target = Runtime;

    fn deref(&self) -> &Runtime {
        // (taken by the drop only)
        self.0.as_ref().expect("the runtime lives as long as its owner")
    }
}

impl Drop for NetRuntime {
    fn drop(&mut self) {
        if let Some(runtime) = self.0.take() {
            runtime.shutdown_timeout(LONGEST);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;
    use std::time::Instant;

    fn runtime() -> NetRuntime {
        NetRuntime::new(
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .build()
                .expect("runtime"),
        )
    }

    #[test]
    fn a_stuck_job_does_not_hold_the_exit() {
        let rt = runtime();
        let (started, running) = channel();
        let (release, held) = channel::<()>();
        rt.spawn_blocking(move || {
            started.send(()).expect("told");
            let _ = held.recv();
        });
        running.recv().expect("the job runs");
        let before = Instant::now();
        drop(rt);
        let waited = before.elapsed();
        drop(release);
        assert!(waited >= LONGEST && waited < LONGEST * 3, "{waited:?}");
    }

    #[test]
    fn a_job_about_to_end_is_waited_for() {
        let rt = runtime();
        let (started, running) = channel();
        let (done, ended) = channel();
        rt.spawn_blocking(move || {
            started.send(()).expect("told");
            std::thread::sleep(Duration::from_millis(100));
            done.send(()).expect("told");
        });
        running.recv().expect("the job runs");
        drop(rt);
        assert!(ended.try_recv().is_ok(), "the job ended before the drop returned");
    }
}
