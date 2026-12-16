//! Cargo.toml for the generated project.

use super::ProjectType;
use std::fs;
use std::path::Path;

pub(super) fn create_cargo_toml(path: &Path, name: &str, p_type: ProjectType) -> std::io::Result<()> {
    // Dependency version for consumer projects — always points to the latest
    // published release on crates.io, not the CLI's own version.
    const TOXI_VERSION: &str = "3.1.0";
    let (features_comment, features_list, extra_deps) = match p_type {
        ProjectType::Fullstack => (
            "full — everything included",
            r#"features = ["full"]"#,
            "",
        ),
        ProjectType::Api => (
            "all features except templates (use fullstack if you need HTML)",
            r#"default-features = false, features = ["database", "auth", "queue", "cache", "realtime", "mail", "storage", "graphql", "plugin", "security", "utils"]"#,
            "",
        ),
        ProjectType::Microservice => (
            "all features except templates (use fullstack if you need HTML)",
            r#"default-features = false, features = ["database", "auth", "queue", "cache", "realtime", "mail", "storage", "graphql", "plugin", "security", "utils"]"#,
            r#"
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }"#,
        ),
        ProjectType::Serverless => (
            "minimal — add features as needed (database, auth, queue, ...)",
            r#"default-features = false, features = ["minimal"]"#,
            r#"
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }"#,
        ),
    };

    let content = format!(
        r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2021"

[dependencies]
# Toxi — only the features this project type needs: {features_comment}.
# To add more: toxi = {{ features = ["auth", "realtime", ...] }}
        toxi = {{ version = "{TOXI_VERSION}", {features_list} }}

tokio = {{ version = "1", features = ["full"] }}

serde = {{ version = "1", features = ["derive"] }}
serde_json = "1"{extra_deps}

[dev-dependencies]
toxi-testing = "{TOXI_VERSION}"
"#,
        name = name,
        TOXI_VERSION = TOXI_VERSION,
        features_comment = features_comment,
        features_list = features_list,
        extra_deps = extra_deps,
    );

    fs::write(path.join("Cargo.toml"), content)
}
