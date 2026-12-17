//! Build settings worth picking for the user.
//!
//! Two things dominate a Rust build that nobody configures: linking, which is
//! most of the wall time on an incremental rebuild, and memory, where cargo
//! will happily start one codegen job per core and run the machine out of RAM
//! on a large dependency graph.

use std::process::Command;

/// A faster linker, if one is installed. mold first, then lld.
///
/// Neither is a dependency: if they are not there we say nothing and the
/// default linker is used.
pub fn fast_linker() -> Option<&'static str> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    ["mold", "lld"].into_iter().find(|linker| which(linker))
}

fn which(binary: &str) -> bool {
    Command::new("which")
        .arg(binary)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Total memory in MiB, read from /proc/meminfo.
fn total_memory_mib() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = text.lines().find(|l| l.starts_with("MemTotal:"))?;
    let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kib / 1024)
}

/// How many jobs to let cargo run at once.
///
/// cargo defaults to one per core. A codegen unit of a large crate can want
/// well over a gigabyte, so on a machine with more cores than spare memory the
/// default is how a build ends up swapping or getting OOM-killed. Roughly one
/// job per gigabyte, never fewer than one and never more than the core count.
pub fn job_limit() -> Option<usize> {
    let cores = std::thread::available_parallelism().ok()?.get();
    let mib = total_memory_mib()?;
    let by_memory = (mib / 1024).max(1) as usize;
    if by_memory < cores {
        Some(by_memory)
    } else {
        None
    }
}

/// Apply the above to a cargo invocation.
pub fn tune(cmd: &mut Command) {
    if let Some(linker) = fast_linker() {
        let existing = std::env::var("RUSTFLAGS").unwrap_or_default();
        if !existing.contains("link-arg=-fuse-ld") {
            let flag = format!("-C link-arg=-fuse-ld={linker}");
            let combined = if existing.is_empty() {
                flag
            } else {
                format!("{existing} {flag}")
            };
            cmd.env("RUSTFLAGS", combined);
        }
    }
    if let Some(jobs) = job_limit() {
        cmd.arg("--jobs").arg(jobs.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_job_limit_never_exceeds_the_core_count() {
        if let Some(jobs) = job_limit() {
            assert!(jobs >= 1);
            assert!(jobs <= std::thread::available_parallelism().unwrap().get());
        }
    }

    #[test]
    fn memory_is_readable_on_this_platform() {
        if cfg!(target_os = "linux") {
            assert!(total_memory_mib().unwrap_or(0) > 0);
        }
    }

    #[test]
    fn an_existing_rustflags_is_not_thrown_away() {
        // tune() only ever appends, so a user's own flags survive.
        let mut cmd = Command::new("cargo");
        std::env::set_var("RUSTFLAGS", "--cfg mine");
        tune(&mut cmd);
        std::env::remove_var("RUSTFLAGS");
        let kept = cmd
            .get_envs()
            .find(|(k, _)| *k == std::ffi::OsStr::new("RUSTFLAGS"))
            .and_then(|(_, v)| v)
            .map(|v| v.to_string_lossy().to_string());
        if let Some(value) = kept {
            assert!(value.contains("--cfg mine"), "{value}");
        }
    }
}
