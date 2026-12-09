// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Starts and stops servoshell with no window and a WebDriver server, in a profile of its own.
//!
//! # Isolation
//!
//! Every [`Shell`] is a new operating-system process with its own throw-away profile directory.
//! Nothing is read from, or written to, the user's own profile:
//!
//! * `--temporary-storage` tells servoshell to keep no storage or cache on disk;
//! * `--config-dir` points at a directory inside the profile;
//! * `HOME` and the XDG (and Windows) directory variables point inside the profile too, so
//!   that no default location outside it is reached;
//! * the whole profile is deleted when the shell is dropped.
//!
//! Cookies, local storage and the HTTP cache of the engine live in memory in the process, so a
//! new process starts with none of them.

use std::ffi::OsString;
use std::fs;
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use tempfile::TempDir;

use crate::error::{Error, Result, ResultExt};
use crate::webdriver::Client;

/// The environment variable that names the servoshell to run.
pub const SERVOSHELL_ENV: &str = "PRECK_SERVOSHELL";

/// How the shell is started.
#[derive(Clone, Debug)]
pub struct ShellOptions {
    /// The servoshell program. When `None`: `$PRECK_SERVOSHELL`, or the servoshell that sits in
    /// the same directory as this program.
    pub servoshell: Option<PathBuf>,
    /// Width and height of the page area, in pixels.
    pub window_size: (u32, u32),
    /// Keep the profile in this directory instead of a throw-away one. This turns the isolation
    /// off: the state of one run is then seen by the next run that uses the same directory. It
    /// exists to check that the isolation tests can see a leak.
    pub profile_dir: Option<PathBuf>,
    /// The port of the WebDriver server. When `None`, a free one is chosen.
    pub port: Option<u16>,
    /// How long to wait for the WebDriver server to come up.
    pub start_timeout: Duration,
}

impl Default for ShellOptions {
    fn default() -> Self {
        ShellOptions {
            servoshell: None,
            window_size: (1024, 740),
            profile_dir: None,
            port: None,
            start_timeout: Duration::from_secs(60),
        }
    }
}

/// A running servoshell. It is stopped, and its profile deleted, when this value is dropped.
pub struct Shell {
    child: Option<Child>,
    port: u16,
    log_path: PathBuf,
    _scratch: TempDir,
}

impl Shell {
    /// Starts servoshell and waits until its WebDriver server answers.
    pub fn start(options: &ShellOptions) -> Result<Shell> {
        let program = find_servoshell(options.servoshell.as_deref())?;
        let scratch = tempfile::Builder::new()
            .prefix("preck-headless-")
            .tempdir()
            .context("cannot create a directory for the run")?;
        let profile = match &options.profile_dir {
            Some(dir) => dir.clone(),
            None => scratch.path().join("profile"),
        };
        let mut env_dirs = Vec::new();
        for name in ["home", "config", "data", "cache", "state"] {
            let dir = profile.join(name);
            fs::create_dir_all(&dir).context(format!("cannot create {}", dir.display()))?;
            env_dirs.push((name, dir));
        }
        let dir_of = |name: &str| -> PathBuf {
            env_dirs
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, dir)| dir.clone())
                .unwrap_or_default()
        };

        let port = match options.port {
            Some(port) => port,
            None => free_port()?,
        };
        let log_path = scratch.path().join("servoshell.log");
        let log = fs::File::create(&log_path)?;

        let mut command = Command::new(&program);
        command
            .arg("--headless")
            .arg(format!("--webdriver={port}"))
            .arg("--window-size")
            .arg(format!(
                "{}x{}",
                options.window_size.0, options.window_size.1
            ))
            .arg("--config-dir")
            .arg(dir_of("config"));
        if options.profile_dir.is_none() {
            command.arg("--temporary-storage");
        }
        command
            .arg("about:blank")
            .env("HOME", dir_of("home"))
            .env("USERPROFILE", dir_of("home"))
            .env("XDG_CONFIG_HOME", dir_of("config"))
            .env("XDG_DATA_HOME", dir_of("data"))
            .env("XDG_CACHE_HOME", dir_of("cache"))
            .env("XDG_STATE_HOME", dir_of("state"))
            .env("APPDATA", dir_of("config"))
            .env("LOCALAPPDATA", dir_of("data"))
            .stdin(Stdio::null())
            .stdout(Stdio::from(log.try_clone()?))
            .stderr(Stdio::from(log));
        stop_with_parent(&mut command);
        let child = command
            .spawn()
            .context(format!("cannot start {}", program.display()))?;

        let mut shell = Shell {
            child: Some(child),
            port,
            log_path,
            _scratch: scratch,
        };
        shell.wait_until_ready(options.start_timeout)?;
        Ok(shell)
    }

    /// The `host:port` of the WebDriver server.
    pub fn address(&self) -> String {
        format!("127.0.0.1:{}", self.port)
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// What servoshell has written to its output so far (the last 4000 characters).
    pub fn log_tail(&self) -> String {
        let text = fs::read_to_string(&self.log_path).unwrap_or_default();
        let start = text.len().saturating_sub(4000);
        let start = (start..=text.len())
            .find(|&index| text.is_char_boundary(index))
            .unwrap_or(text.len());
        text[start..].to_owned()
    }

    /// Waits until the process ends. Returns `true` if it did within `timeout`.
    pub fn wait_for_exit(&mut self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            match self.child.as_mut().map(Child::try_wait) {
                Some(Ok(None)) => {},
                _ => return true,
            }
            if Instant::now() >= deadline {
                return false;
            }
            sleep(Duration::from_millis(50));
        }
    }

    fn wait_until_ready(&mut self, timeout: Duration) -> Result<()> {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(child) = self.child.as_mut() {
                if let Ok(Some(status)) = child.try_wait() {
                    return Err(Error::new(format!(
                        "servoshell ended before its WebDriver server was ready ({status}). Its output:\n{}",
                        self.log_tail()
                    )));
                }
            }
            if TcpStream::connect(self.address()).is_ok() {
                // The port is open. Ask for the status to be sure the server answers.
                let mut client = Client::new(self.address(), false);
                if client.ready().is_ok() {
                    return Ok(());
                }
            }
            if Instant::now() >= deadline {
                return Err(Error::new(format!(
                    "servoshell's WebDriver server did not come up within {} s. Its output:\n{}",
                    timeout.as_secs(),
                    self.log_tail()
                )));
            }
            sleep(Duration::from_millis(100));
        }
    }

    /// Stops servoshell: asks it to exit through WebDriver, and kills it if it does not.
    pub fn stop(mut self, client: &mut Client) {
        let asked = client.shutdown_server().is_ok();
        if !asked || !self.wait_for_exit(Duration::from_secs(10)) {
            self.kill();
        }
    }

    fn kill(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for Shell {
    fn drop(&mut self) {
        self.kill();
    }
}

/// The address that servoshell's WebDriver server really binds, as `host:port`. It is all
/// network interfaces, not the loopback address that this program connects to: Servo's own
/// WebDriver code binds `0.0.0.0`, and this crate does not change Servo. Tracked in
/// <https://github.com/Preckster/project-sisu/issues/33>. Update this when that is fixed.
pub fn bound_address(port: u16) -> String {
    format!("0.0.0.0:{port}")
}

/// Makes the engine process end when this program ends, however it ends (Ctrl-C, `kill`, a
/// crash): servoshell ignores SIGTERM, and without this it would stay behind with its WebDriver
/// port open. Linux only; elsewhere the engine is stopped by [`Shell`]'s drop and by the
/// shutdown request only.
#[cfg(target_os = "linux")]
fn stop_with_parent(command: &mut Command) {
    use std::os::unix::process::CommandExt;

    // SAFETY: the closure runs in the child between fork and exec and only calls `prctl`, which
    // is async-signal-safe. SIGKILL is used because servoshell ignores SIGTERM.
    unsafe {
        command.pre_exec(|| {
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
}

#[cfg(not(target_os = "linux"))]
fn stop_with_parent(_command: &mut Command) {}

/// Finds the servoshell program.
pub fn find_servoshell(given: Option<&Path>) -> Result<PathBuf> {
    if let Some(path) = given {
        return check_program(path.to_owned());
    }
    if let Some(path) = std::env::var_os(SERVOSHELL_ENV).filter(|value| !value.is_empty()) {
        return check_program(PathBuf::from(path));
    }
    let name = OsString::from(format!("servoshell{}", std::env::consts::EXE_SUFFIX));
    let beside_us = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(&name)));
    match beside_us {
        Some(path) if path.is_file() => Ok(path),
        _ => Err(Error::new(format!(
            "cannot find servoshell. Build it (`./mach build`), then either run this program from the same \
             directory, pass --servoshell PATH, or set {SERVOSHELL_ENV}"
        ))),
    }
}

fn check_program(path: PathBuf) -> Result<PathBuf> {
    if path.is_file() {
        Ok(path)
    } else {
        Err(Error::new(format!(
            "servoshell not found at {}",
            path.display()
        )))
    }
}

/// A TCP port on the local machine that nothing is listening on right now.
fn free_port() -> Result<u16> {
    let listener =
        TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).context("cannot find a free port")?;
    Ok(listener.local_addr()?.port())
}
