//! Vercel Functions: the files `toxi new --serverless vercel` and
//! `toxi deploy --target vercel` write.
//!
//! The project stays a normal `src/main.rs` server. Vercel's Rust runtime
//! builds it and runs it as a function, which is billed per request rather
//! than for as long as an instance is up.

use std::fs;
use std::path::Path;

/// What the function needs on disk at run time besides the binary.
pub(crate) fn include_files(path: &Path) -> String {
    let mut globs = vec!["toxi.toml".to_string()];
    for dir in ["templates", "content", "migrations"] {
        if path.join(dir).is_dir() {
            globs.push(format!("{dir}/**"));
        }
    }
    if globs.len() == 1 {
        globs.pop().unwrap_or_default()
    } else {
        format!("{{{}}}", globs.join(","))
    }
}

pub(crate) fn vercel_json(include: &str) -> String {
    format!(
        r#"{{
  "$schema": "https://openapi.vercel.sh/vercel.json",
  "functions": {{
    "src/main.rs": {{ "includeFiles": "{include}", "maxDuration": 30 }}
  }}
}}
"#
    )
}

const VERCELIGNORE: &str = "/target\n.git\n*.db\n*.log\n.env\n.env*\n";

/// Write `vercel.json` and `.vercelignore`, leaving either alone if it is
/// already there. Returns the paths written.
pub(crate) fn write_files(path: &Path) -> std::io::Result<Vec<String>> {
    let mut wrote = Vec::new();
    let json = path.join("vercel.json");
    if !json.exists() {
        fs::write(&json, vercel_json(&include_files(path)))?;
        wrote.push(json.display().to_string());
    }
    let ignore = path.join(".vercelignore");
    if !ignore.exists() {
        fs::write(&ignore, VERCELIGNORE)?;
        wrote.push(ignore.display().to_string());
    }
    Ok(wrote)
}

/// Add the `serverless` feature to the `toxi` dependency line.
pub(crate) fn enable_feature(manifest: &str) -> Option<String> {
    add_toxi_feature(manifest, "serverless")
}

/// Add one feature to the `toxi = { ... }` line. `None` when there is no
/// such line or the feature is already on.
pub(crate) fn add_toxi_feature(manifest: &str, feature: &str) -> Option<String> {
    let quoted = format!("\"{feature}\"");
    let mut out = String::with_capacity(manifest.len() + 16);
    let mut done = false;
    for line in manifest.lines() {
        let trimmed = line.trim_start();
        if !done && trimmed.starts_with("toxi = {") {
            if line.contains(&quoted) {
                return None;
            }
            let changed = if let Some(at) = line.find("features = [") {
                let at = at + "features = [".len();
                format!("{}{quoted}, {}", &line[..at], &line[at..])
            } else {
                line.replacen(" }", &format!(", features = [{quoted}] }}"), 1)
            };
            out.push_str(&changed);
            done = true;
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    done.then_some(out)
}

/// The end of a generated `main`, made to run as a function on Vercel.
pub(crate) fn patch_main(main: &str) -> Option<String> {
    const RUN: &str = "    app.run().await\n}";
    const SERVE: &str = "    Server::new(router()).workers(1).listen(addr.as_str()).await\n}";
    if main.contains(RUN) {
        return Some(main.replacen(
            RUN,
            "    // On Vercel this runs as a function, billed per request.\n    \
             if toxi::serverless::vercel::in_vercel() {\n        \
             return toxi::serverless::vercel::serve(app.into_router()).await;\n    \
             }\n    app.run().await\n}",
            1,
        ));
    }
    if main.contains(SERVE) {
        return Some(main.replacen(
            SERVE,
            "    // On Vercel this runs as a function, billed per request.\n    \
             if toxi::serverless::vercel::in_vercel() {\n        \
             return toxi::serverless::vercel::serve(router()).await;\n    \
             }\n    Server::new(router()).workers(1).listen(addr.as_str()).await\n}",
            1,
        ));
    }
    None
}

pub(crate) const GUIDE: &str = r#"## Vercel

The app runs as a Vercel Function: billed while it answers a request and
nothing while it waits. Vercel finds `Cargo.toml` and `src/main.rs` and
builds it with its Rust runtime.

    vercel deploy

`toxi::serverless::vercel::serve` takes over when `main` sees it is running
on Vercel; anywhere else the server starts as usual. Files the app reads at
run time are listed under `includeFiles` in `vercel.json`, and `public/`
is served by Vercel's CDN without starting the function.

The function's disk is read-only, so point `DATABASE_URL` at a hosted
database and set it in the project's environment variables. Use
`DbPool::connect_lazy` so a request that does not need the database does
not wait for a connection.
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feature_goes_into_an_existing_list() {
        let m = "[dependencies]\ntoxi = { version = \"4\", features = [\"full\"] }\n";
        let out = enable_feature(m).unwrap();
        assert!(out.contains("features = [\"serverless\", \"full\"]"), "{out}");
    }

    #[test]
    fn feature_list_is_added_when_there_is_none() {
        let m = "toxi = { version = \"4\", default-features = false }\n";
        let out = enable_feature(m).unwrap();
        assert!(out.contains("default-features = false, features = [\"serverless\"] }"), "{out}");
    }

    #[test]
    fn both_generated_mains_are_patched() {
        let api = "fn main() {\n    app.run().await\n}\n";
        assert!(patch_main(api).unwrap().contains("serve(app.into_router())"));
        let bare = "    Server::new(router()).workers(1).listen(addr.as_str()).await\n}\n";
        assert!(patch_main(bare).unwrap().contains("serve(router())"));
        assert!(patch_main("fn main() {}").is_none());
    }

    #[test]
    fn include_list_names_what_exists() {
        let dir = std::env::temp_dir().join(format!("toxi-vercel-inc-{}", std::process::id()));
        fs::create_dir_all(dir.join("templates")).unwrap();
        assert_eq!(include_files(&dir), "{toxi.toml,templates/**}");
        let json: serde_json::Value = serde_json::from_str(&vercel_json(&include_files(&dir))).unwrap();
        assert_eq!(json["functions"]["src/main.rs"]["includeFiles"], "{toxi.toml,templates/**}");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn any_feature_can_be_added_once() {
        let m = "toxi = { version = \"4\", default-features = false, features = [\"database\"] }\n";
        let out = add_toxi_feature(m, "openapi").unwrap();
        assert!(out.contains("features = [\"openapi\", \"database\"]"), "{out}");
        assert!(add_toxi_feature(&out, "openapi").is_none());
    }
}
