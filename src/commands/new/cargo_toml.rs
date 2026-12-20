//! Cargo.toml for the generated project.

use super::ProjectType;
use std::fs;
use std::path::Path;

pub(super) fn create_cargo_toml(path: &Path, name: &str, p_type: ProjectType) -> std::io::Result<()> {
    // A caret requirement, so a generated project picks up whatever 4.x is
    // published. Pinning an exact version here means the template breaks the
    // moment the CLI is ahead of crates.io, which it usually is.
    // Keep this on the CLI's own major.
    const TOXI_VERSION: &str = "4";
    let (features_comment, features_list, extra_deps) = match p_type {
        ProjectType::Fullstack => (
            "full, everything included",
            r#"features = ["full"]"#,
            "",
        ),
        ProjectType::Api => (
            "all features except templates (use fullstack if you need HTML)",
            r#"default-features = false, features = ["database", "auth", "queue", "cache", "realtime", "mail", "storage", "graphql", "plugin", "security", "utils"]"#,
            "",
        ),
        ProjectType::Microservice => (
            "service-shaped: no templates, plus gRPC for the hops between services",
            r#"default-features = false, features = ["database", "auth", "queue", "cache", "realtime", "mail", "storage", "graphql", "plugin", "security", "utils", "grpc"]"#,
            r#"
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter", "json"] }
prost = "0.13""#,
        ),
        ProjectType::Bare => (
            "none. HTTP, routing and extractors only, so the data layer is yours",
            r#"default-features = false"#,
            "\nthiserror = \"2\"",
        ),
        ProjectType::Serverless => (
            "minimal plus the Lambda runtime, add more as needed (database, auth, ...)",
            r#"default-features = false, features = ["minimal", "lambda"]"#,
            r#"
tracing = "0.1"
tracing-subscriber = { version = "0.3", default-features = false, features = ["fmt", "env-filter"] }"#,
        ),
    };

    // The bare project brings its own data layer, so it says so where
    // someone will actually look: next to the dependency they will add.
    let byo_note = if matches!(p_type, ProjectType::Bare) {
        r#"
# Your data layer goes here. Toxi has no opinion. sqlx, diesel, sea-orm,
# rbatis, a REST client, a text file: add it and use it from a handler.
# Handlers may return AnyResult<Response>, so `?` works on its errors
# with no conversion.
#
# toxi-db is available too, if you want it:
#   toxi = { version = "4", default-features = false, features = ["database"] }
"#
    } else {
        ""
    };

    // A function sandbox runs one invocation at a time, so the multi-thread
    // runtime and the signal handlers are weight with nothing to carry.
    let tokio_features = match p_type {
        ProjectType::Serverless => r#""rt", "macros", "net", "time", "io-util""#,
        _ => r#""full""#,
    };

    // Shipping a function means paging the whole binary in on every cold
    // start, so the dist profile goes further for this one.
    let extra_profile = match p_type {
        // Smaller is faster here: the whole binary is paged in on every
        // cold start. Raise this to 3 if a handler is compute-bound.
        ProjectType::Serverless => "strip = \"symbols\"\nopt-level = \"s\"\n",
        _ => "",
    };

    let dev_deps = match p_type {
        ProjectType::Serverless => "\nhttp = \"1\"",
        _ => "",
    };

    let content = format!(
        r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2021"

[dependencies]
# Toxi, only the features this project type needs: {features_comment}.
# To add more: toxi = {{ features = ["auth", "realtime", ...] }}
toxi = {{ version = "{TOXI_VERSION}", {features_list} }}
{byo_note}
tokio = {{ version = "1", features = [{tokio_features}] }}

serde = {{ version = "1", features = ["derive"] }}
serde_json = "1"{extra_deps}

[dev-dependencies]
toxi-testing = "{TOXI_VERSION}"{dev_deps}

# Debug info is most of what a debug build spends its time, memory and disk
# on, and line tables are enough for a readable backtrace.
[profile.dev]
debug = "line-tables-only"
split-debuginfo = "unpacked"

# Dependencies are built once and then left alone, so optimising them costs
# the first build and pays back on every run after it.
[profile.dev.package."*"]
opt-level = 2
debug = false

# Balanced: thin LTO gets most of the speed of fat LTO for a fraction of the
# memory, and leaving codegen-units alone keeps the build parallel.
[profile.release]
opt-level = 3
lto = "thin"
strip = "debuginfo"

# The one you ship. Slower to build and hungry for memory - one codegen unit
# means one thread - so it is a separate profile rather than the default.
[profile.dist]
inherits = "release"
lto = "fat"
codegen-units = 1
panic = "abort"
{extra_profile}"#,
        name = name,
        tokio_features = tokio_features,
        extra_profile = extra_profile,
        dev_deps = dev_deps,
        TOXI_VERSION = TOXI_VERSION,
        features_comment = features_comment,
        features_list = features_list,
        extra_deps = extra_deps,
        byo_note = byo_note,
    );

    fs::write(path.join("Cargo.toml"), content)
}
