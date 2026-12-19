//! Verifies that generated projects compile for every project type.

use super::*;
use std::path::PathBuf;

// run_test changes the process working directory, so these tests cannot
// run at the same time. Serial also keeps four cold cargo checks from
// eating all RAM on small machines.
static CWD_GUARD: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn project_type_arg(p_type: ProjectType) -> &'static str {
    match p_type {
        ProjectType::Fullstack => "fullstack",
        ProjectType::Api => "api",
        ProjectType::Microservice => "microservice",
        ProjectType::Serverless => "serverless",
        ProjectType::Bare => "bare",
    }
}

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("CARGO_MANIFEST_DIR parent")
        .to_path_buf()
}

fn patch_section() -> String {
    let root = workspace_root();
    // package name, then the directory it lives in. The facade is the one
    // place those differ: the package is toxi, the directory is toxi-facade.
    let crates: [(&str, &str); 19] = [
        ("toxi", "toxi-facade"),
        ("toxi-testing", "toxi-testing"),
        ("toxi-core", "toxi-core"),
        ("toxi-config", "toxi-config"),
        ("toxi-middleware", "toxi-middleware"),
        ("toxi-db", "toxi-db"),
        ("toxi-auth", "toxi-auth"),
        ("toxi-queue", "toxi-queue"),
        ("toxi-cache", "toxi-cache"),
        ("toxi-realtime", "toxi-realtime"),
        ("toxi-template", "toxi-template"),
        ("toxi-mail", "toxi-mail"),
        ("toxi-storage", "toxi-storage"),
        ("toxi-macros", "toxi-macros"),
        ("toxi-utils", "toxi-utils"),
        ("toxi-openapi", "toxi-openapi"),
        ("toxi-graphql", "toxi-graphql"),
        ("toxi-plugin", "toxi-plugin"),
        ("toxi-security", "toxi-security"),
    ];
    let mut section = String::from("\n[patch.crates-io]\n");
    for (krate, dir) in &crates {
        // Split-repo checkouts have no sibling crate dirs; only patch
        // crates present on disk so generated projects fall back to
        // published crates.io versions elsewhere.
        if !root.join(dir).join("Cargo.toml").exists() {
            continue;
        }
        let path = root.join(dir).display().to_string();
        section.push_str(&format!("{krate} = {{ path = \"{path}\" }}\n"));
    }
    section
}

fn run_test(p_type: ProjectType) {
    let _guard = CWD_GUARD.lock().expect("cwd test lock");
    let dir = tempfile::tempdir().expect("tempdir");
    let original = std::env::current_dir().expect("current_dir");
    std::env::set_current_dir(dir.path()).expect("chdir");

    let name = match p_type {
        ProjectType::Fullstack => "test-fullstack",
        ProjectType::Api => "test-api",
        ProjectType::Microservice => "test-microservice",
        ProjectType::Serverless => "test-serverless",
        ProjectType::Bare => "test-bare",
    };

    create_project(name, Some(project_type_arg(p_type).into()), None, &[])
        .expect("create_project should succeed");

    let cargo_path = dir.path().join(name).join("Cargo.toml");
    let mut content = std::fs::read_to_string(&cargo_path).expect("read Cargo.toml");
    content.push_str(&patch_section());
    std::fs::write(&cargo_path, content).expect("write patched Cargo.toml");

    let output = std::process::Command::new("cargo")
        .args(["check"])
        .current_dir(dir.path().join(name))
        .output()
        .expect("cargo check");

    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);

    std::env::set_current_dir(original).expect("restore cwd");

    assert!(
        output.status.success(),
        "cargo check failed for {p_type:?}\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );
}

#[test]
fn test_fullstack_project_compiles() {
    run_test(ProjectType::Fullstack);
}

#[test]
fn test_api_project_compiles() {
    run_test(ProjectType::Api);
}

#[test]
fn test_microservice_project_compiles() {
    run_test(ProjectType::Microservice);
}

#[test]
fn test_serverless_project_compiles() {
    run_test(ProjectType::Serverless);
}

#[test]
fn test_bare_project_compiles() {
    run_test(ProjectType::Bare);
}
