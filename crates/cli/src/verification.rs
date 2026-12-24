// Dashboard jobs can recheck only explicit, already-existing private profiles.
// They never start login, link a project, mutate cloud resources, or show raw CLI output.
use crate::connections::{self, Provider};
use std::{
    collections::HashMap,
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
enum State {
    Pending(JoinHandle<bool>),
    Verified,
    Failed,
}
struct Job {
    state: State,
    started: Instant,
}
#[derive(Default)]
pub struct Verifications {
    jobs: HashMap<Provider, Job>,
}
impl Verifications {
    pub fn start(&mut self, p: Provider) -> Result<(), &'static str> {
        if let Some(job) = self.jobs.get(&p) {
            if matches!(job.state, State::Pending(_)) {
                return Err("busy");
            }
            if job.started.elapsed() < Duration::from_secs(3) {
                return Err("rate-limited");
            }
        }
        let path = connections::profile(p, false).map_err(|_| "no-profile")?;
        let lock = connections::profile_lock(&path).map_err(|_| "busy")?;
        let worker = thread::spawn(move || {
            let _lock = lock;
            connections::verify_locked(p, &path).unwrap_or(false)
        });
        self.jobs.insert(
            p,
            Job {
                state: State::Pending(worker),
                started: Instant::now(),
            },
        );
        Ok(())
    }
    pub fn tick(&mut self) {
        for job in self.jobs.values_mut() {
            if matches!(&job.state,State::Pending(worker) if worker.is_finished()) {
                if let State::Pending(worker) = std::mem::replace(&mut job.state, State::Failed) {
                    job.state = if worker.join().unwrap_or(false) {
                        State::Verified
                    } else {
                        State::Failed
                    };
                }
            }
        }
    }
    pub fn snapshot(&self, p: Provider) -> &'static str {
        match self.jobs.get(&p).map(|j| &j.state) {
            None => r#"{"state":"idle"}"#,
            Some(State::Pending(_)) => r#"{"state":"pending"}"#,
            Some(State::Verified) => r#"{"state":"verified"}"#,
            Some(State::Failed) => r#"{"state":"failed"}"#,
        }
    }
    pub fn all(&self) -> String {
        format!(
            "{{{}}}",
            Provider::ALL
                .iter()
                .map(|p| format!("\"{}\":{}", p.id(), self.snapshot(*p)))
                .collect::<Vec<_>>()
                .join(",")
        )
    }
}
impl Drop for Verifications {
    fn drop(&mut self) {
        // Native verification can refresh credentials; let a started check
        // complete rather than force-killing it during graceful shutdown.
        for (_, job) in self.jobs.drain() {
            if let State::Pending(worker) = job.state {
                let _ = worker.join();
            }
        }
    }
}
