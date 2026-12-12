//! The candidate fgbudget: copied into private state (forge-ci hands it over read-only and
//! not executable) and started on loopback with a cleared environment and explicit flags.
use std::fs::{self, File, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use rustix::process::{Pid, Signal, kill_process_group};

use crate::Outcome;
use crate::spawning::spawning;

pub struct Server {
    child: Child,
    // Reaping frees the numeric ID for reuse, so the group kill is disarmed once reaped.
    group: Option<Pid>,
    /// The one listener: the Actual protocol, the API and the web UI.
    pub base: String,
    executable: PathBuf,
    state: tempfile::TempDir,
}

/// The address in the server's "fgbudget is serving ... listen=127.0.0.1:N" line.
fn served_base(log: &str) -> Option<String> {
    let line = log
        .lines()
        .find(|line| line.contains("fgbudget is serving"))?;
    let (_, rest) = line.split_once("listen=")?;
    let address = rest.split_whitespace().next()?;
    Some(format!("http://{address}"))
}

impl Server {
    /// Starts `serve` on a free loopback port with an empty data directory. `ui_dir` replaces
    /// the embedded bundle.
    pub async fn start(binary: &Path, ui_dir: Option<&Path>) -> Outcome<Self> {
        Self::start_with(binary, ui_dir, "").await
    }

    /// The same server as a development one: `dev_token` then signs people in without a
    /// provider, and the web UI takes a token offered as `#token=`.
    pub async fn start_dev(binary: &Path, ui_dir: Option<&Path>) -> Outcome<Self> {
        Self::start_with(binary, ui_dir, "dev_mode = true\n").await
    }

    /// The same with `config` as the whole config file, for a server with optional parts on.
    pub async fn start_with(binary: &Path, ui_dir: Option<&Path>, config: &str) -> Outcome<Self> {
        let state = tempfile::tempdir().map_err(|e| e.to_string())?;
        let executable = state.path().join("fgbudget-server");
        fs::create_dir(state.path().join("data")).map_err(|e| e.to_string())?;
        fs::write(state.path().join("config.toml"), config).map_err(|e| e.to_string())?;
        let log = File::create(state.path().join("server.log")).map_err(|e| e.to_string())?;
        let err = log.try_clone().map_err(|e| e.to_string())?;
        let mut command = Command::new(&executable);
        command
            .env_clear()
            .args(["serve", "--config", "config.toml", "--data-dir", "data"])
            .args(["--log-format", "text"])
            // Port 0: the server binds a port of the kernel's choosing and logs it. A port
            // picked here first could go to another journey before the server took it.
            .args(["--listen", "127.0.0.1:0"])
            .current_dir(state.path())
            .stdin(Stdio::null())
            .stdout(Stdio::from(log))
            .stderr(Stdio::from(err))
            .process_group(0);
        if let Some(ui_dir) = ui_dir {
            command.arg("--ui-dir").arg(ui_dir);
        }
        // Held from the copy to the start: see `spawning`.
        let spawning = spawning();
        fs::copy(binary, &executable).map_err(|e| format!("copy the candidate: {e}"))?;
        fs::set_permissions(&executable, Permissions::from_mode(0o700))
            .map_err(|e| e.to_string())?;
        let child = command
            .spawn()
            .map_err(|e| format!("start the candidate: {e}"))?;
        drop(spawning);
        let group = i32::try_from(child.id()).ok().and_then(Pid::from_raw);
        let mut server = Self {
            child,
            group,
            base: String::new(),
            executable,
            state,
        };
        server.ready().await?;
        Ok(server)
    }

    /// `dev-key` on this server's data: an API key of `user`, or with `is_session` a session
    /// token as a sign-in leaves one. The first user named is the owner.
    pub fn dev_token(&self, user: &str, is_session: bool) -> Outcome<String> {
        let mut command = Command::new(&self.executable);
        command
            .env_clear()
            .args(["dev-key", "--config", "config.toml", "--data-dir", "data"])
            .args(["--user", user])
            .current_dir(self.state.path())
            .stdin(Stdio::null());
        if is_session {
            command.arg("--session");
        }
        let spawning = spawning();
        let child = command
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        drop(spawning);
        let output = child
            .and_then(Child::wait_with_output)
            .map_err(|e| format!("run dev-key: {e}"))?;
        let token = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if !output.status.success() || token.is_empty() {
            let said = String::from_utf8_lossy(&output.stderr);
            return Err(format!("dev-key failed: {}", said.trim()));
        }
        Ok(token)
    }

    /// The listener answers the web UI's page.
    async fn ready(&mut self) -> Outcome {
        let deadline = Instant::now() + Duration::from_secs(20);
        let client = reqwest::Client::builder()
            .no_proxy()
            .build()
            .map_err(|e| e.to_string())?;
        while Instant::now() < deadline {
            if let Ok(Some(status)) = self.child.try_wait() {
                self.group = None;
                return Err(format!("the candidate exited: {status}\n{}", self.log()));
            }
            if self.base.is_empty() {
                self.base = served_base(&self.log()).unwrap_or_default();
            }
            if !self.base.is_empty()
                && client
                    .get(format!("{}/", self.base))
                    .send()
                    .await
                    .is_ok_and(|reply| reply.status().is_success())
            {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        Err(format!(
            "the candidate did not become ready\n{}",
            self.log()
        ))
    }

    /// The last 4 KiB the server logged, for a failure message.
    pub fn log(&self) -> String {
        let bytes = fs::read(self.state.path().join("server.log")).unwrap_or_default();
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

    /// SIGTERM, then a clean exit within 15 seconds.
    pub async fn stop(mut self) -> Outcome {
        let Some(group) = self.group.take() else {
            return Err("the candidate already exited".into());
        };
        let _ = kill_process_group(group, Signal::TERM);
        match self.exit_within(Duration::from_secs(15)).await {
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
