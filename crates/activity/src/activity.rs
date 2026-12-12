use std::sync::Mutex;
use std::time::Instant;

/// One background job as the status page shows it. Times are Unix seconds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobState {
    pub name: &'static str,
    pub is_enabled: bool,
    /// A run is under way since this time.
    pub running_since: Option<i64>,
    /// When the last finished run ended.
    pub last_run_at: Option<i64>,
    /// Whether that run succeeded. `None` until one has finished.
    pub last_ok: Option<bool>,
    pub next_run_at: Option<i64>,
}

impl JobState {
    fn new(name: &'static str, is_enabled: bool) -> Self {
        Self {
            name,
            is_enabled,
            running_since: None,
            last_run_at: None,
            last_ok: None,
            next_run_at: None,
        }
    }
}

/// Reads the jobs something else keeps the state of: the worker keeps its own.
pub type JobSource = Box<dyn Fn() -> Vec<JobState> + Send + Sync>;

/// What the server is doing: its jobs, in the order declared, and since when it runs.
pub struct Activity {
    started: Instant,
    jobs: Mutex<Vec<JobState>>,
    sources: Mutex<Vec<JobSource>>,
}

impl Default for Activity {
    fn default() -> Self {
        Self {
            started: Instant::now(),
            jobs: Mutex::default(),
            sources: Mutex::default(),
        }
    }
}

impl Activity {
    /// One per server, made when it starts: the uptime counts from here.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whole seconds since the server started.
    pub fn uptime_secs(&self) -> u64 {
        self.started.elapsed().as_secs()
    }

    /// Changes one job's state, adding the job when nothing declared it.
    fn change(&self, name: &'static str, change: impl FnOnce(&mut JobState)) {
        let Ok(mut jobs) = self.jobs.lock() else {
            return;
        };
        let index = match jobs.iter().position(|job| job.name == name) {
            Some(index) => index,
            None => {
                jobs.push(JobState::new(name, true));
                jobs.len() - 1
            }
        };
        if let Some(job) = jobs.get_mut(index) {
            change(job);
        }
    }

    /// Lists a job before its first run. A job that is off stays listed, as off.
    pub fn declare(&self, name: &'static str, is_enabled: bool) {
        self.change(name, |job| job.is_enabled = is_enabled);
    }

    pub fn started(&self, name: &'static str, at: i64) {
        self.change(name, |job| job.running_since = Some(at));
    }

    pub fn finished(&self, name: &'static str, at: i64, is_ok: bool) {
        self.change(name, |job| {
            job.running_since = None;
            job.last_run_at = Some(at);
            job.last_ok = Some(is_ok);
        });
    }

    /// Says when the job runs next. `None`: nothing is scheduled.
    pub fn scheduled(&self, name: &'static str, next_at: Option<i64>) {
        self.change(name, |job| job.next_run_at = next_at);
    }

    /// Lists, after the jobs kept here, whatever `source` answers each time it is asked.
    pub fn watch(&self, source: JobSource) {
        if let Ok(mut sources) = self.sources.lock() {
            sources.push(source);
        }
    }

    pub fn jobs(&self) -> Vec<JobState> {
        let mut jobs = self
            .jobs
            .lock()
            .map_or_else(|_| Vec::new(), |jobs| jobs.clone());
        if let Ok(sources) = self.sources.lock() {
            jobs.extend(sources.iter().flat_map(|source| source()));
        }
        jobs
    }
}
