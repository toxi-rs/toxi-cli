//! Building, launching and stopping the project's binary.

use super::RunOptions;
#[cfg(unix)]
use nix::sys::signal::{kill, Signal};
#[cfg(unix)]
use nix::unistd::Pid;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// Build the project binary. Returns true on success.
///
/// Standard output is inherited rather than piped, since a piped stream
/// that is never drained risks deadlock when the pipe buffer fills, with
/// the consequence that the build would stall while the watcher waits.
/// Standard error is piped and streamed line by line so that compilation
/// progress remains visible in realtime while the watcher remains active.
pub(super) fn build_project(project_root: &Path, bin_name: &str) -> Result<bool, Box<dyn std::error::Error>> {
    let mut cmd = Command::new("cargo");
    crate::build_env::tune(&mut cmd);
    cmd.arg("build")
        .arg("--bin")
        .arg(bin_name)
        .stdout(Stdio::inherit())
        .stderr(Stdio::piped())
        .current_dir(project_root);

    let mut child = cmd.spawn()?;

    // Stream stderr in real-time so the user sees compilation progress
    let stderr = child.stderr.take().unwrap();
    let reader = BufReader::new(stderr);
    for line in reader.lines().map_while(Result::ok) {
        eprintln!("{}", line);
    }

    let status = child.wait()?;
    Ok(status.success())
}

/// Start the compiled binary in the background. Returns immediately.
pub(super) fn start_binary(
    child_lock: &Arc<Mutex<Option<Child>>>,
    binary_path: &Path,
    options: &RunOptions,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut cmd = Command::new(binary_path);
    apply_run_env(&mut cmd, options);
    let child = cmd
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .stdin(Stdio::inherit())
        .spawn()?;
    *child_lock.lock().unwrap_or_else(|e| e.into_inner()) = Some(child);
    Ok(())
}

/// Resolve the binary path from project metadata.
pub(super) fn resolve_binary_path(project_root: &Path, options: &RunOptions) -> (String, PathBuf) {
    let bin_name = options
        .bin
        .clone()
        .unwrap_or_else(|| {
            // Read package name from Cargo.toml
            let cargo_toml = project_root.join("Cargo.toml");
            std::fs::read_to_string(&cargo_toml)
                .ok()
                .and_then(|content| package_name_from_manifest(&content))
                .unwrap_or_else(|| "app".to_string())
        });
    let binary_path = project_root.join("target").join("debug").join(&bin_name);
    (bin_name, binary_path)
}

/// Read [package] name from Cargo.toml text.
///
/// Only the [package] section counts. Workspace manifests have other name
/// keys that would resolve to the wrong binary.
pub(super) fn package_name_from_manifest(content: &str) -> Option<String> {
    let mut in_package = false;
    for raw in content.lines() {
        let line = raw.trim();
        if line.starts_with('[') {
            in_package = line == "[package]";
            continue;
        }
        if !in_package {
            continue;
        }
        if let Some(rest) = line.strip_prefix("name") {
            if let Some(value) = rest.trim_start().strip_prefix('=') {
                let value = value
                    .split('#')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .trim_matches('"')
                    .trim();
                if !value.is_empty() {
                    return Some(value.to_string());
                }
            }
        }
    }
    None
}

/// Watch source and config paths only.
///
/// Watching the whole project root also watches target/ and .git/, so every
/// build fires file events and triggers another rebuild.
pub(super) fn default_watch_paths(project_root: &Path) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for dir in ["src", "migrations", "seeds", "templates", "tests"] {
        let p = project_root.join(dir);
        if p.exists() {
            paths.push(p);
        }
    }
    for file in ["Cargo.toml", "Cargo.lock", "toxi.toml", ".env"] {
        let p = project_root.join(file);
        if p.exists() {
            paths.push(p);
        }
    }
    if paths.is_empty() {
        paths.push(project_root.to_path_buf());
    }
    paths
}

/// Gracefully stop a running process with SIGTERM, then SIGKILL if needed.
pub(super) fn graceful_stop(child_lock: &Arc<Mutex<Option<Child>>>) {
    let mut lock = child_lock.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(ref mut child) = *lock {
        // SIGTERM first so in-flight requests finish.
        // Toxi servers take up to 3s to drain, so wait 5s before killing.
        // Windows has no SIGTERM, so there it goes straight to the kill below.
        #[cfg(unix)]
        {
            let pid = child.id();
            let _ = kill(Pid::from_raw(pid as i32), Signal::SIGTERM);
        }

        // Wait up to 5s for graceful shutdown
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            match child.try_wait() {
                Ok(Some(_)) => {
                    *lock = None;
                    return;
                }
                Ok(None) => thread::sleep(Duration::from_millis(50)),
                Err(_) => break,
            }
        }

        // Force kill if still running
        let _ = child.kill();
        let _ = child.wait();
    }
    *lock = None;
}

/// Spawn `cargo run` (used by `serve` / `run_project_once`).
pub(super) fn spawn_cargo_run(release: bool, options: &RunOptions) -> std::io::Result<Child> {
    let mut command = Command::new("cargo");
    crate::build_env::tune(&mut command);
    command.arg("run");
    if release {
        command.arg("--release");
    }
    if let Some(bin) = &options.bin {
        command.arg("--bin").arg(bin);
    }
    apply_run_env(&mut command, options);
    command
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .stdin(Stdio::inherit())
        .spawn()
}

pub fn apply_run_env(command: &mut Command, options: &RunOptions) {
    if let Some(host) = &options.host {
        command.env("SERVER_HOST", host);
    }
    if let Some(port) = options.port {
        command.env("SERVER_PORT", port.to_string());
    }
    // dev defaults to development, so the debug error page shows up here
    // and not on a server that simply never set the variable
    match &options.env {
        Some(environment) => command.env("TOXI_ENV", environment),
        None => command.env("TOXI_ENV", "development"),
    };
}
