//! The candidate server: started from its exact path with a cleared environment, a minimal
//! config file and a working directory it cannot write, in its own process group.
use std::fs::{DirBuilder, File, OpenOptions};
use std::net::{Ipv4Addr, TcpListener};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use rustix::process::{Pid, Signal, kill_process_group};

use crate::Outcome;
use crate::http::Http;

/// The Actual release the config advertises, which `GET /info` must repeat.
pub const ACTUAL_VERSION: &str = "26.10.0";
const READY_WITHIN: Duration = Duration::from_secs(20);
const STOP_WITHIN: Duration = Duration::from_secs(15);

pub struct Server {
    child: Child,
    // Reaping frees the numeric ID for reuse, so the group kill is disarmed once reaped.
    group: Option<Pid>,
    pub base: String,
    /// The only directory the server may write.
    pub data_dir: PathBuf,
    /// Where the server runs: empty and read-only, as an image's root filesystem is.
    pub working_dir: PathBuf,
    log: PathBuf,
}

/// The whole config: a loopback listener, the data directory and readable log lines.
pub fn config_text(port: u16, data_dir: &Path) -> Outcome<String> {
    let data_dir = data_dir.to_str().ok_or("the data directory is not UTF-8")?;
    // A JSON string is a TOML basic string for every character a path here can hold.
    let data_dir = serde_json::to_string(data_dir).map_err(|e| e.to_string())?;
    Ok(format!(
        "listen = \"127.0.0.1:{port}\"\ndata_dir = {data_dir}\n\
         actual_version = \"{ACTUAL_VERSION}\"\n\n[log]\nformat = \"text\"\n"
    ))
}

fn free_port() -> Outcome<u16> {
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .and_then(|listener| listener.local_addr())
        .map(|address| address.port())
        .map_err(|e| format!("cannot choose a loopback port: {e}"))
}

fn directory(path: &Path, mode: u32) -> Outcome {
    DirBuilder::new()
        .mode(mode)
        .create(path)
        .map_err(|e| format!("cannot create {}: {e}", path.display()))
}

impl Server {
    /// Starts `serve --config <state>/config.toml` with nothing else: no flag, no variable.
    pub fn start(executable: &Path, state: &Path) -> Outcome<Self> {
        let (data_dir, working_dir) = (state.join("data"), state.join("cwd"));
        directory(&data_dir, 0o700)?;
        directory(&working_dir, 0o500)?;
        let port = free_port()?;
        let config = state.join("config.toml");
        std::fs::write(&config, config_text(port, &data_dir)?)
            .map_err(|e| format!("cannot write the config: {e}"))?;
        let log = state.join("server.log");
        let out = OpenOptions::new()
            .create_new(true)
            .append(true)
            .mode(0o600)
            .open(&log)
            .map_err(|e| format!("cannot create the server log: {e}"))?;
        let err = File::try_clone(&out).map_err(|e| format!("cannot share the server log: {e}"))?;
        let child = Command::new(executable)
            .env_clear()
            .arg("serve")
            .arg("--config")
            .arg(&config)
            .current_dir(&working_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::from(out))
            .stderr(Stdio::from(err))
            .process_group(0)
            .spawn()
            .map_err(|e| format!("cannot start the candidate: {e}"))?;
        let group = i32::try_from(child.id()).ok().and_then(Pid::from_raw);
        Ok(Self {
            child,
            group,
            base: format!("http://127.0.0.1:{port}"),
            data_dir,
            working_dir,
            log,
        })
    }

    /// Waits until the health endpoint answers, failing early when the process exits.
    pub async fn ready(&mut self, http: &Http) -> Outcome {
        let deadline = Instant::now() + READY_WITHIN;
        while Instant::now() < deadline {
            if let Ok(Some(status)) = self.child.try_wait() {
                self.group = None;
                return Err(format!("the candidate exited before readiness: {status}"));
            }
            if http
                .get("/info")
                .await
                .is_ok_and(|reply| reply.status == 200)
            {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        Err("the candidate did not become ready within 20 seconds".into())
    }

    /// The last 4 KiB the server logged, for a failure message.
    pub fn log_tail(&self) -> String {
        let bytes = std::fs::read(&self.log).unwrap_or_default();
        String::from_utf8_lossy(&bytes[bytes.len().saturating_sub(4096)..]).into_owned()
    }

    async fn exit_within(&mut self, limit: Duration) -> Option<ExitStatus> {
        let deadline = Instant::now() + limit;
        while Instant::now() < deadline {
            if let Ok(Some(status)) = self.child.try_wait() {
                return Some(status);
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        None
    }

    /// SIGTERM, as a container runtime stops it, then a clean exit within 15 seconds.
    pub async fn stop(&mut self) -> Outcome {
        let Some(group) = self.group.take() else {
            return Err("the candidate already exited".into());
        };
        kill_process_group(group, Signal::TERM)
            .map_err(|e| format!("cannot signal the candidate: {e}"))?;
        match self.exit_within(STOP_WITHIN).await {
            Some(status) if status.success() => Ok(()),
            Some(status) => Err(format!("the candidate stopped uncleanly: {status}")),
            None => {
                let _ = kill_process_group(group, Signal::KILL);
                let _ = self.child.wait();
                Err("the candidate ignored SIGTERM for 15 seconds".into())
            }
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        if let Some(group) = self.group.take() {
            let _ = kill_process_group(group, Signal::KILL);
            let _ = self.child.wait();
        }
    }
}
