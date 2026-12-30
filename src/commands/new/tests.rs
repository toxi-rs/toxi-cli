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

/// Generated projects resolve toxi from crates.io. For working on the
/// framework and the CLI together, `TOXI_CLI_PATCH=path` points them at the
/// sibling checkouts and `TOXI_CLI_PATCH=git` at each repo's main.
fn patch_section() -> String {
    let mode = std::env::var("TOXI_CLI_PATCH").unwrap_or_default();
    if mode != "path" && mode != "git" {
        return String::new();
    }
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
        let entry = if mode == "path" {
            format!("{krate} = {{ path = \"{}\" }}\n", root.join(dir).display())
        } else {
            format!(
                "{krate} = {{ git = \"https://github.com/toxi-rs/{krate}.git\", branch = \"main\" }}\n"
            )
        };
        section.push_str(&entry);
    }
    section
}

/// Puts the working directory back however the test ends. Without this a
/// panic leaves the process inside a tempdir that is about to be deleted,
/// and every later test fails on `current_dir` instead of on its own work.
struct Cwd(PathBuf);

impl Drop for Cwd {
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.0);
    }
}

fn run_test(p_type: ProjectType) {
    run_test_on(p_type, None);
}

fn run_test_on(p_type: ProjectType, serverless: Option<&str>) {
    // A failing test poisons the lock. Taking the inner guard anyway keeps
    // one failure from reading as five, with the real one buried.
    let _guard = CWD_GUARD.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().expect("tempdir");
    let _cwd = Cwd(std::env::current_dir().expect("current_dir"));
    std::env::set_current_dir(dir.path()).expect("chdir");

    let name = match p_type {
        ProjectType::Fullstack => "test-fullstack",
        ProjectType::Api => "test-api",
        ProjectType::Microservice => "test-microservice",
        ProjectType::Serverless => "test-serverless",
        ProjectType::Bare => "test-bare",
    };

    create_project_with_orm(name, Some(project_type_arg(p_type).into()), None, &[], serverless, None)
        .expect("create_project should succeed");
    if serverless == Some("vercel") {
        let root = dir.path().join(name);
        assert!(root.join("vercel.json").exists());
        let main = std::fs::read_to_string(root.join("src/main.rs")).unwrap();
        assert!(main.contains("serverless::vercel::serve"), "{main}");
    }

    let has_db = matches!(p_type, ProjectType::Api | ProjectType::Fullstack | ProjectType::Microservice);
    run_generators(&dir.path().join(name), has_db);

    let cargo_path = dir.path().join(name).join("Cargo.toml");
    let mut content = std::fs::read_to_string(&cargo_path).expect("read Cargo.toml");
    content.push_str(&patch_section());
    std::fs::write(&cargo_path, content).expect("write patched Cargo.toml");

    let output = std::process::Command::new("cargo")
        .args(["check", "--tests"])
        .current_dir(dir.path().join(name))
        .output()
        .expect("cargo check");

    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(
        output.status.success(),
        "cargo check failed for {p_type:?}\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );
}

/// Every `toxi generate` kind, run inside the project, so the check below
/// compiles their output too. Without a data layer, model has to refuse.
fn run_generators(root: &std::path::Path, model_expected: bool) {
    use crate::commands::make::*;
    std::env::set_current_dir(root).expect("chdir into project");
    let fields: Vec<String> = vec!["title:string".into(), "views:optional_integer".into()];
    let model = make_model("BlogPost", &fields);
    assert_eq!(model.is_ok(), model_expected, "generate model: {model:?}");
    make_route("posts").expect("route");
    make_controller("Posts").expect("controller");
    make_middleware("Audit").expect("middleware");
    make_service("Billing").expect("service");
    make_validator("CreatePost").expect("validator");
    make_job("SendDigest").expect("job");
    make_policy("Post").expect("policy");
    make_event("PostPublished").expect("event");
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

#[test]
fn test_vercel_api_project_compiles() {
    run_test_on(ProjectType::Api, Some("vercel"));
}

#[test]
fn test_vercel_bare_project_compiles() {
    run_test_on(ProjectType::Bare, Some("vercel"));
}

/// `--orm` scaffolds build their ORM from scratch, which is minutes per
/// project, so these run on request: `cargo test -- --ignored orm`.
fn run_orm_test(orm: &str) {
    let _guard = CWD_GUARD.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().expect("tempdir");
    let _cwd = Cwd(std::env::current_dir().expect("current_dir"));
    std::env::set_current_dir(dir.path()).expect("chdir");

    let name = format!("test-{orm}");
    create_project_with_orm(&name, None, None, &[], None, Some(orm)).expect("create_project");
    let root = dir.path().join(&name);
    let toml = std::fs::read_to_string(root.join("toxi.toml")).unwrap();
    assert!(toml.contains("[migrations]") && toml.contains("tool = "), "{toml}");

    run_generators(&root, true);

    let cargo_path = root.join("Cargo.toml");
    let mut content = std::fs::read_to_string(&cargo_path).unwrap();
    assert!(!content.contains("Your data layer goes here"), "{content}");
    content.push_str(&patch_section());
    std::fs::write(&cargo_path, content).unwrap();

    let output = std::process::Command::new("cargo")
        .args(["build", "--tests"])
        .current_dir(&root)
        .output()
        .expect("cargo build");
    assert!(
        output.status.success(),
        "cargo build failed for --orm {orm}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
#[ignore = "builds diesel"]
fn orm_diesel_project_compiles() {
    run_orm_test("diesel");
}

#[test]
#[ignore = "builds sea-orm"]
fn orm_seaorm_project_compiles() {
    run_orm_test("seaorm");
}

#[test]
#[ignore = "builds sqlx"]
fn orm_sqlx_project_compiles() {
    run_orm_test("sqlx");
}

#[test]
fn orm_flags_that_do_not_fit_together_are_refused() {
    let _guard = CWD_GUARD.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().expect("tempdir");
    let _cwd = Cwd(std::env::current_dir().expect("current_dir"));
    std::env::set_current_dir(dir.path()).expect("chdir");
    let err = create_project_with_orm("a", Some("api".into()), None, &[], None, Some("diesel"))
        .unwrap_err()
        .to_string();
    assert!(err.contains("bare"), "{err}");
    let err = create_project_with_orm("b", Some("bare".into()), None, &[], None, Some("toxi-db"))
        .unwrap_err()
        .to_string();
    assert!(err.contains("api"), "{err}");
    assert!(create_project_with_orm("c", None, None, &[], None, Some("mongo")).is_err());
}

#[test]
fn features_are_checked_and_turned_on() {
    let _guard = CWD_GUARD.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().expect("tempdir");
    let _cwd = Cwd(std::env::current_dir().expect("current_dir"));
    std::env::set_current_dir(dir.path()).expect("chdir");
    let err = create_project_with_orm("a", Some("api".into()), None, &["redis".into()], None, None)
        .unwrap_err()
        .to_string();
    assert!(err.contains("cache-redis"), "{err}");
    assert!(!dir.path().join("a").exists(), "a refused flag leaves nothing behind");
    let wanted = ["openapi".to_string(), "cache-redis".to_string()];
    create_project_with_orm("b", Some("api".into()), None, &wanted, None, None).unwrap();
    let manifest = std::fs::read_to_string(dir.path().join("b/Cargo.toml")).unwrap();
    let toxi = manifest.lines().find(|l| l.starts_with("toxi = {")).unwrap();
    assert!(toxi.contains("\"openapi\"") && toxi.contains("\"cache-redis\""), "{toxi}");
    assert!(toxi.contains("version = \"4\""), "{toxi}");
}
