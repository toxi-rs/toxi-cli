//! `toxi build`: a `cargo build` with the flags passed through.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::output::{build_failed, build_success, header, info};

pub struct BuildOptions {
    pub release: bool,
    pub profile: Option<String>,
    pub target: Option<String>,
    pub features: Option<String>,
    pub all_features: bool,
    pub no_default_features: bool,
    pub out_dir: Option<String>,
    pub frozen: bool,
    pub locked: bool,
    pub manifest_path: Option<String>,
    pub verbose: bool,
}

pub fn build_project(opts: BuildOptions) -> Result<(), Box<dyn std::error::Error>> {
    header("Building Toxi project");

    let mut command = Command::new("cargo");
    command.arg("build");

    if let Some(profile) = opts.profile {
        command.arg("--profile").arg(profile);
    } else if opts.release {
        command.arg("--release");
        info("Building in release mode");
    }

    if let Some(target) = opts.target {
        command.arg("--target").arg(target);
    }

    if let Some(features) = opts.features {
        command.arg("--features").arg(features);
    }
    if opts.all_features {
        command.arg("--all-features");
    }
    if opts.no_default_features {
        command.arg("--no-default-features");
    }

    if opts.frozen {
        command.arg("--frozen");
    }
    if opts.locked {
        command.arg("--locked");
    }

    if let Some(manifest_path) = opts.manifest_path {
        command.arg("--manifest-path").arg(manifest_path);
    }

    if opts.verbose {
        command.arg("-v");
    }

    let Some(out_dir) = opts.out_dir else {
        let status = command.status().map_err(io_err)?;
        return finish(status.success());
    };

    // Cargo's own flag for this is `--artifact-dir` and it is still
    // nightly only, so the copy is ours to do. Asking for the JSON stream
    // is what makes cargo name the files it produced; rendered
    // diagnostics still go to stderr, so the build looks the same.
    command.arg("--message-format=json-render-diagnostics");
    command.stdout(Stdio::piped());

    let output = command.output().map_err(io_err)?;
    if !output.status.success() {
        return finish(false);
    }

    let dest = Path::new(&out_dir);
    fs::create_dir_all(dest)?;

    let mut copied = 0;
    for artifact in local_artifacts(&String::from_utf8_lossy(&output.stdout)) {
        let name = artifact
            .file_name()
            .ok_or_else(|| format!("artifact with no file name: {}", artifact.display()))?;
        fs::copy(&artifact, dest.join(name))?;
        copied += 1;
    }

    info(&format!("Copied {copied} artifact(s) to {out_dir}"));
    finish(true)
}

fn finish(ok: bool) -> Result<(), Box<dyn std::error::Error>> {
    if ok {
        build_success("Compilation completed successfully");
        Ok(())
    } else {
        build_failed("Cargo build process returned errors");
        Err("Build failed".into())
    }
}

fn io_err(err: std::io::Error) -> Box<dyn std::error::Error> {
    Box::new(std::io::Error::other(err.to_string()))
}

/// The binaries and loadable libraries cargo just built for packages in
/// this tree, read off the JSON stream.
///
/// Anything out of the registry or a git checkout is a dependency that
/// happens to be a `cdylib`, not something the user asked to collect.
fn local_artifacts(stream: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();

    for line in stream.lines() {
        let Ok(msg) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        if msg["reason"] != "compiler-artifact" {
            continue;
        }
        let manifest = msg["manifest_path"].as_str().unwrap_or_default();
        if manifest.contains("/.cargo/registry/") || manifest.contains("/.cargo/git/") {
            continue;
        }

        if let Some(exe) = msg["executable"].as_str() {
            found.push(PathBuf::from(exe));
            continue;
        }

        let kinds = msg["target"]["kind"].as_array().cloned().unwrap_or_default();
        let loadable = kinds
            .iter()
            .any(|k| matches!(k.as_str(), Some("cdylib") | Some("staticlib")));
        if !loadable {
            continue;
        }
        for f in msg["filenames"].as_array().cloned().unwrap_or_default() {
            if let Some(f) = f.as_str() {
                found.push(PathBuf::from(f));
            }
        }
    }

    found.sort();
    found.dedup();
    found
}

#[cfg(test)]
mod tests {
    use super::local_artifacts;

    const REGISTRY: &str = "/home/u/.cargo/registry/src/index.crates.io-1/dep-1.0/Cargo.toml";

    fn bin(manifest: &str, exe: &str) -> String {
        format!(
            r#"{{"reason":"compiler-artifact","manifest_path":"{manifest}","executable":"{exe}","filenames":["{exe}"],"target":{{"kind":["bin"]}}}}"#
        )
    }

    #[test]
    fn an_executable_is_collected() {
        let stream = bin("/w/Cargo.toml", "/w/target/debug/app");
        assert_eq!(
            local_artifacts(&stream),
            vec![std::path::PathBuf::from("/w/target/debug/app")]
        );
    }

    #[test]
    fn a_dependency_out_of_the_registry_is_not() {
        let stream = bin(REGISTRY, "/w/target/debug/helper");
        assert!(local_artifacts(&stream).is_empty());
    }

    #[test]
    fn a_plain_rlib_is_not_an_artifact_to_collect() {
        let stream = r#"{"reason":"compiler-artifact","manifest_path":"/w/Cargo.toml","executable":null,"filenames":["/w/target/debug/libapp.rlib"],"target":{"kind":["lib"]}}"#;
        assert!(local_artifacts(stream).is_empty());
    }

    #[test]
    fn a_cdylib_is() {
        let stream = r#"{"reason":"compiler-artifact","manifest_path":"/w/Cargo.toml","executable":null,"filenames":["/w/target/debug/libapp.so"],"target":{"kind":["cdylib"]}}"#;
        assert_eq!(
            local_artifacts(stream),
            vec![std::path::PathBuf::from("/w/target/debug/libapp.so")]
        );
    }

    #[test]
    fn build_finished_and_other_lines_are_skipped() {
        let stream = format!(
            "{}\n{}\n{}",
            r#"{"reason":"build-script-executed"}"#,
            bin("/w/Cargo.toml", "/w/target/debug/app"),
            r#"{"reason":"build-finished","success":true}"#
        );
        assert_eq!(local_artifacts(&stream).len(), 1);
    }
}
