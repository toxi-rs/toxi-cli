//! `toxi dev`: the watch/rebuild/restart loop.

use colored::*;
use notify::{RecursiveMode, Watcher};
use std::path::PathBuf;
use std::process::Child;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use std::env;

use super::output;

mod process;
mod watch;

pub use process::apply_run_env;
use process::{
    build_project, default_watch_paths, graceful_stop, resolve_binary_path, spawn_cargo_run,
    start_binary,
};
use watch::{default_ignore_patterns, should_reload};

/// Find the project root by searching for `toxi.toml` or `Cargo.toml`
/// starting from the current directory and walking up the tree.
fn find_project_root() -> Option<PathBuf> {
    let mut current = std::env::current_dir().ok()?;
    loop {
        if current.join("toxi.toml").exists() || current.join("Cargo.toml").exists() {
            return Some(current);
        }
        if !current.pop() {
            return None;
        }
    }
}

/// Load `.env` from the project root, if present.
fn load_dotenv() {
    if env::var("TOXI_SKIP_DOTENV").is_err() {
        if let Some(root) = find_project_root() {
            let env_path = root.join(".env");
            if env_path.exists() {
                let _ = dotenv::from_path(&env_path);
                return;
            }
        }
        let _ = dotenv::dotenv();
    }
}

#[derive(Debug, Clone, Default)]
pub struct RunOptions {
    pub host: Option<String>,
    pub port: Option<u16>,
    pub env: Option<String>,
    pub bin: Option<String>,
    /// TOXI_ENV when `--env` is not given. `dev` says development; `serve`
    /// says nothing, and an unset TOXI_ENV is production.
    pub default_env: Option<&'static str>,
}

#[derive(Debug, Clone, Default)]
pub struct DevOptions {
    pub run: RunOptions,
    pub watch: Vec<PathBuf>,
    pub ignore: Vec<String>,
    pub hot_reload: bool,
}

pub fn run_project_once(
    release: bool,
    options: &RunOptions,
) -> Result<(), Box<dyn std::error::Error>> {
    load_dotenv();
    output::debug("Loading environment variables from .env");

    if release {
        output::info("Starting Toxi server in release mode");
    } else {
        output::info("Starting Toxi project in debug mode");
    }
    output::debug(&format!("Server options: {:?}", options));

    let mut child = spawn_cargo_run(release, options)?;
    let status = child.wait()?;
    if status.success() {
        output::success("Process completed successfully");
        Ok(())
    } else {
        Err(format!("process exited with status {status}").into())
    }
}

pub fn start_dev_server(options: DevOptions) -> Result<(), Box<dyn std::error::Error>> {
    load_dotenv();

    if !options.hot_reload {
        output::warning("Hot reload disabled; running project once");
        return run_project_once(false, &options.run);
    }

    let project_root = find_project_root()
        .ok_or("No Cargo.toml found in current or parent directories")?;

    // Determine binary name and path
    let (bin_name, binary_path) = resolve_binary_path(&project_root, &options.run);
    output::debug(&format!("Binary target: {}", bin_name));
    output::debug(&format!("Binary path: {}", binary_path.display()));

    output::success("Starting Toxi development server");
    output::info("Watching for file changes");

    // Build once, then start the server when the build succeeds. A failed
    // initial build must not terminate the watcher, since the user corrects
    // compilation errors while the watcher remains active and the server
    // starts upon the first successful rebuild.
    let child_process: Arc<Mutex<Option<Child>>> = Arc::new(Mutex::new(None));
    // Nothing here may end the watcher. A build that does not compile, a
    // cargo that is not on PATH, a binary that will not start - all of them
    // are things the user is about to fix in an editor, and the watcher has
    // to be alive to notice when they do.
    match build_project(&project_root, &bin_name) {
        Ok(true) => {
            if let Err(err) = start_binary(&child_process, &binary_path, &options.run) {
                output::error(&format!(
                    "Built, but the server would not start ({err}); watching for changes."
                ));
            }
        }
        Ok(false) => {
            output::error("Initial build failed; watching for fixes. The server will start once the build succeeds.");
        }
        Err(err) => {
            output::error(&format!(
                "Could not run cargo ({err}); watching for changes."
            ));
        }
    }

    let watch_paths = if options.watch.is_empty() {
        default_watch_paths(&project_root)
    } else {
        options.watch.clone()
    };
    let ignore_patterns = default_ignore_patterns(&options.ignore);

    let (tx, rx) = std::sync::mpsc::channel();
    let mut watcher = notify::recommended_watcher(move |res| {
        let _ = tx.send(res);
    })?;

    for path in &watch_paths {
        if path.exists() {
            watcher.watch(path, RecursiveMode::Recursive)?;
        } else {
            println!("⚠️  Watch path not found: {}", path.display());
        }
    }

    // State for the compile-ahead loop
    let should_rebuild: Arc<Mutex<bool>> = Arc::new(Mutex::new(false));
    let build_in_progress: Arc<Mutex<bool>> = Arc::new(Mutex::new(false));

    let mut last_restart = Instant::now();
    let debounce_duration = Duration::from_millis(200);

    loop {
        // Poll with a timeout. A change that lands mid-build must rebuild
        // once the build finishes. Blocking recv would wait for another file
        // change that may never come, and that rebuild is lost.
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(Ok(event)) => {
                if should_reload(&event, &ignore_patterns) {
                    let now = Instant::now();
                    if now.duration_since(last_restart) > debounce_duration {
                        *should_rebuild.lock().unwrap_or_else(|e| e.into_inner()) = true;
                        last_restart = now;
                    }
                }
            }
            Ok(Err(err)) => println!("Watch error: {err:?}"),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }

        // Report a server that exited on its own without terminating the
        // watcher, since the user corrects runtime failures in the same
        // manner as compilation failures while the watcher remains active.
        // The slot is cleared so the next successful build starts a fresh
        // process rather than attempting a graceful swap with a dead child.
        {
            let mut guard = child_process.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(ref mut child) = *guard {
                match child.try_wait() {
                    Ok(Some(status)) => {
                        if status.success() {
                            output::info("Server exited; waiting for changes.");
                        } else {
                            output::error(&format!(
                                "Server exited with status {status}; waiting for changes."
                            ));
                        }
                        *guard = None;
                    }
                    Ok(None) => {}
                    Err(err) => {
                        output::error(&format!(
                            "Failed to poll server status ({err}); waiting for changes."
                        ));
                        *guard = None;
                    }
                }
            }
        }

        // Try to rebuild if requested and not already building
        let rebuild_requested = *should_rebuild.lock().unwrap_or_else(|e| e.into_inner());
        let already_building = *build_in_progress.lock().unwrap_or_else(|e| e.into_inner());

        if rebuild_requested && !already_building {
            *should_rebuild.lock().unwrap_or_else(|e| e.into_inner()) = false;
            *build_in_progress.lock().unwrap_or_else(|e| e.into_inner()) = true;

            println!("\n{}", "Changes detected, rebuilding...".yellow());

            // Spawn a build thread so the old server keeps running
            let root = project_root.clone();
            let bname = bin_name.clone();
            let child_lock = child_process.clone();
            let bpath = binary_path.clone();
            let run_opts = options.run.clone();
            let build_flag = build_in_progress.clone();

            thread::spawn(move || {
                let success = build_project(&root, &bname).unwrap_or(false);
                if success {
                    // When no server is running, which follows an initial
                    // build failure or a server crash, the fresh binary is
                    // started directly. Otherwise a graceful swap is
                    // performed through SIGTERM with a wait before restart.
                    let had_server = child_lock.lock().unwrap_or_else(|e| e.into_inner()).is_some();
                    graceful_stop(&child_lock);
                    match start_binary(&child_lock, &bpath, &run_opts) {
                        Ok(()) => {
                            if had_server {
                                println!("{}", "Server restarted with new code.".green());
                            } else {
                                println!("{}", "Build succeeded; server started.".green());
                            }
                        }
                        Err(err) => {
                            println!(
                                "{}",
                                format!("Build succeeded but the server failed to start ({err}); waiting for changes.").yellow()
                            );
                        }
                    }
                } else if child_lock.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
                    println!(
                        "{}",
                        "Build failed, old server is still running.".yellow()
                    );
                } else {
                    println!(
                        "{}",
                        "Build failed; no server is running. Fix the errors and save to retry.".yellow()
                    );
                }
                *build_flag.lock().unwrap_or_else(|e| e.into_inner()) = false;
            });
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests;
