//! Unit tests for watch filtering and manifest parsing.

use super::process::{default_watch_paths, package_name_from_manifest};
use super::watch::{default_ignore_patterns, is_reloadable_path, should_ignore_path};
use std::path::Path;

#[test]
fn extends_ignore_patterns() {
    let patterns = default_ignore_patterns(&["dist".to_string()]);
    assert!(patterns.iter().any(|pattern| pattern == "dist"));
    assert!(patterns.iter().any(|pattern| pattern == "/target/"));
}

#[test]
fn ignores_expected_paths() {
    let patterns = default_ignore_patterns(&[]);
    assert!(should_ignore_path("./target/debug/app", &patterns));
    assert!(should_ignore_path(
        "./dist/bundle.js",
        &["dist".to_string()]
    ));
    assert!(!should_ignore_path("./src/main.rs", &patterns));
}

#[test]
fn marks_reloadable_files() {
    assert!(is_reloadable_path(Path::new("src/main.rs")));
    assert!(is_reloadable_path(Path::new("toxi.toml")));
    assert!(!is_reloadable_path(Path::new("README.txt")));
}

#[test]
fn reads_package_name_only_from_package_section() {
    let manifest = "[workspace]\nmembers = [\"a\"]\n\n[workspace.package]\nname = \"workspace-name\"\n\n[package]\nname = \"real-bin\"\nversion = \"0.1.0\"\n";
    assert_eq!(
        package_name_from_manifest(manifest).as_deref(),
        Some("real-bin")
    );
}

#[test]
fn reads_package_name_without_spaces_and_comment() {
    let manifest = "[package]\nname=\"tight\" # trailing comment\n";
    assert_eq!(
        package_name_from_manifest(manifest).as_deref(),
        Some("tight")
    );
}

#[test]
fn returns_none_without_package_section() {
    let manifest = "[workspace]\nmembers = []\n";
    assert_eq!(package_name_from_manifest(manifest), None);
}

#[test]
fn default_watch_paths_prefers_src_over_root() {
    let root = std::env::temp_dir().join(format!(
        "toxi-dev-watch-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(root.join("src")).expect("create src");
    std::fs::write(root.join("Cargo.toml"), "[package]\nname = \"x\"\n")
        .expect("write manifest");

    let paths = default_watch_paths(&root);
    assert!(paths.iter().any(|p| p.ends_with("src")));
    assert!(paths.iter().any(|p| p.ends_with("Cargo.toml")));
    assert!(!paths.iter().any(|p| p == &root));

    std::fs::remove_dir_all(&root).ok();
}

fn toxi_env_of(options: &super::RunOptions) -> Option<String> {
    let mut command = std::process::Command::new("true");
    super::apply_run_env(&mut command, options);
    command
        .get_envs()
        .find(|(key, _)| *key == "TOXI_ENV")
        .and_then(|(_, value)| value.map(|v| v.to_string_lossy().into_owned()))
}

#[test]
fn serve_without_env_leaves_toxi_env_unset() {
    // what serve builds: no --env, no default, so the app runs as production
    let serve = super::RunOptions::default();
    assert_eq!(toxi_env_of(&serve), None);
}

#[test]
fn dev_without_env_is_development() {
    let dev = super::RunOptions { default_env: Some("development"), ..Default::default() };
    assert_eq!(toxi_env_of(&dev).as_deref(), Some("development"));
}

#[test]
fn explicit_env_wins() {
    let opts = super::RunOptions {
        env: Some("staging".into()),
        default_env: Some("development"),
        ..Default::default()
    };
    assert_eq!(toxi_env_of(&opts).as_deref(), Some("staging"));
}
