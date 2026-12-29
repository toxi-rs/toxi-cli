//! `toxi doctor` - report the state of a project, and say what is wrong with it.
//!
//! The old version asked whether a handful of environment variables were set
//! and called a project unhealthy when they were not. That was wrong twice
//! over: an application reads its settings through `Config::load`, which takes
//! them from `toxi.toml` and `.env` as readily as from the environment, so a
//! correctly configured project was reported as broken; and a variable being
//! set says nothing about whether the thing behind it works.
//!
//! This reads the configuration the way the application does, then checks the
//! things that actually stop a project running.

use std::path::{Path, PathBuf};
use std::process::Command;

use colored::Colorize;

use crate::commands::db_runner;

mod runner;
use runner::{check_runner, count_files};

/// What a check found.
enum Finding {
    Ok(String),
    /// Works, but will bite later.
    Warn(String, String),
    /// Will not work.
    Bad(String, String),
}

struct Report {
    findings: Vec<(String, Finding)>,
}

impl Report {
    fn new() -> Self {
        Self {
            findings: Vec::new(),
        }
    }

    fn ok(&mut self, what: &str, detail: impl Into<String>) {
        self.findings
            .push((what.to_string(), Finding::Ok(detail.into())));
    }

    fn warn(&mut self, what: &str, detail: impl Into<String>, fix: impl Into<String>) {
        self.findings.push((
            what.to_string(),
            Finding::Warn(detail.into(), fix.into()),
        ));
    }

    fn bad(&mut self, what: &str, detail: impl Into<String>, fix: impl Into<String>) {
        self.findings
            .push((what.to_string(), Finding::Bad(detail.into(), fix.into())));
    }

    fn print(&self) -> (usize, usize) {
        let mut warnings = 0;
        let mut problems = 0;
        let width = self
            .findings
            .iter()
            .map(|(what, _)| what.len())
            .max()
            .unwrap_or(0);

        for (what, finding) in &self.findings {
            match finding {
                Finding::Ok(detail) => {
                    println!("  {} {:width$}  {}", "ok".green(), what, detail.dimmed());
                }
                Finding::Warn(detail, fix) => {
                    warnings += 1;
                    println!("  {} {:width$}  {}", "warn".yellow(), what, detail);
                    println!("  {:width$}        {}", "", fix.dimmed(), width = width + 2);
                }
                Finding::Bad(detail, fix) => {
                    problems += 1;
                    println!("  {} {:width$}  {}", "bad".red(), what, detail);
                    println!("  {:width$}        {}", "", fix.dimmed(), width = width + 2);
                }
            }
        }
        (warnings, problems)
    }
}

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

fn version_of(binary: &str) -> Option<String> {
    let out = Command::new(binary).arg("--version").output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Hide the password in a connection string before printing it.
fn redact(url: &str) -> String {
    // scheme://user:password@host/db -> scheme://user:***@host/db
    let Some(at) = url.rfind('@') else {
        return url.to_string();
    };
    let Some(scheme_end) = url.find("://") else {
        return url.to_string();
    };
    let credentials = &url[scheme_end + 3..at];
    match credentials.find(':') {
        Some(colon) => format!(
            "{}{}:***{}",
            &url[..scheme_end + 3],
            &credentials[..colon],
            &url[at..]
        ),
        None => url.to_string(),
    }
}

fn check_toolchain(report: &mut Report) {
    match version_of("rustc") {
        Some(v) => report.ok("rustc", v),
        None => report.bad(
            "rustc",
            "not found on PATH",
            "install Rust: https://rustup.rs",
        ),
    }
    match version_of("cargo") {
        Some(v) => report.ok("cargo", v),
        None => report.bad("cargo", "not found on PATH", "install Rust: https://rustup.rs"),
    }
    match crate::build_env::fast_linker() {
        Some(linker) => report.ok("linker", format!("{linker}, builds will use it")),
        None => report.warn(
            "linker",
            "using the default linker",
            "installing mold or lld makes rebuilds noticeably faster",
        ),
    }
}

fn check_project(report: &mut Report, root: &Path) {
    report.ok("project", root.display().to_string());

    if root.join("toxi.toml").exists() {
        report.ok("toxi.toml", "present");
    } else {
        report.warn(
            "toxi.toml",
            "not found",
            "settings fall back to defaults and the environment",
        );
    }

}

fn check_config(report: &mut Report, config: &toxi_config::Config, declared: bool) {
    report.ok(
        "environment",
        format!("{} ({})", config.app.environment, config.environment().as_str()),
    );
    report.ok(
        "listen",
        format!("{}:{}", config.server.host, config.server.port),
    );

    // Port availability, which is the one that actually stops a server starting.
    let addr = format!("{}:{}", config.server.host, config.server.port);
    match std::net::TcpListener::bind(&addr) {
        Ok(listener) => {
            drop(listener);
            report.ok("port", "free");
        }
        Err(e) => report.warn(
            "port",
            format!("{addr} is not bindable ({e})"),
            "something else is using it, or the host is not an address on this machine",
        ),
    }

    if config.database.url.is_empty() {
        if declared {
            report.ok(
                "database",
                "no url; the configured runner carries its own connection details",
            );
        } else {
            report.warn(
                "database",
                "no url configured",
                "set DATABASE_URL, or [database] url in toxi.toml",
            );
        }
    } else {
        report.ok("database", redact(&config.database.url));
    }

    // The checks worth making are about values that are wrong, not missing.
    let secret = &config.security.jwt_secret;
    if secret.is_empty() {
        report.warn(
            "jwt secret",
            "not set",
            "sign-in tokens cannot be issued until JWT_SECRET is set",
        );
    } else if secret.contains("change-me") || secret.len() < 32 {
        let why = if secret.contains("change-me") {
            "still the placeholder"
        } else {
            "shorter than 32 characters"
        };
        if config.is_production() {
            report.bad(
                "jwt secret",
                format!("{why}, in production"),
                "anyone who knows it can forge a signed-in session",
            );
        } else {
            report.warn(
                "jwt secret",
                why,
                "set JWT_SECRET to something private before deploying",
            );
        }
    } else {
        report.ok("jwt secret", "set");
    }

    if config.is_production() && config.app.debug {
        report.bad(
            "debug",
            "on in production",
            "error pages will leak internals to whoever asks",
        );
    }
}

/// Can the configured database be reached, and is the schema there?
fn check_database(report: &mut Report, url: &str) {
    // doctor is called from inside the CLI's runtime, so building another one
    // here panics. Borrow the one that is already running when there is one.
    let run = |future| match tokio::runtime::Handle::try_current() {
        Ok(handle) => tokio::task::block_in_place(|| handle.block_on(future)),
        Err(_) => tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a current-thread runtime")
            .block_on(future),
    };

    run(async {
        use toxi_db::Database;
        match tokio::time::timeout(
            std::time::Duration::from_secs(5),
            toxi_db::DbPool::connect(url),
        )
        .await
        {
            Ok(Ok(pool)) => {
                report.ok("database reachable", "connected");
                match pool.query("SELECT COUNT(*) FROM _migrations").await {
                    Ok(_) => report.ok("migrations", "table present"),
                    Err(_) => report.warn(
                        "migrations",
                        "no migration table",
                        "run: toxi migrate run",
                    ),
                }
            }
            Ok(Err(e)) => report.bad(
                "database reachable",
                format!("{e}"),
                "check the url, and that the server is running",
            ),
            Err(_) => report.bad(
                "database reachable",
                "timed out after 5s",
                "check the host and port, and anything in between",
            ),
        }
    });
}

pub fn run_doctor() -> Result<(), Box<dyn std::error::Error>> {
    println!("\n{}\n", "toxi doctor".bold());

    let mut report = Report::new();
    check_toolchain(&mut report);

    let root = find_project_root();
    match &root {
        Some(root) => {
            // Load from the project root, the way the application would.
            let _ = std::env::set_current_dir(root);
            check_project(&mut report, root);
        }
        None => {
            report.warn(
                "project",
                "no toxi.toml or Cargo.toml in this directory or above it",
                "run this inside a project to check its configuration",
            );
        }
    }

    if let Some(root) = &root {
        let runner = db_runner::Runner::load();
        let declared = match &runner {
            Ok(runner) => {
                check_runner(&mut report, runner);
                match runner.tool {
                    // its own layout: directories for diesel, a crate for sea-orm
                    Some(t) => report.ok("migrations", format!("{}, kept by {}", runner.migrations.dir.display(), t.name())),
                    None => count_files(&mut report, root, "migrations", &runner.migrations),
                }
                count_files(&mut report, root, "seeds", &runner.seeds);
                runner.any_declared()
            }
            Err(e) => {
                report.bad(
                    "runner",
                    format!("{e}"),
                    "every database command will fail the same way",
                );
                true
            }
        };

        match toxi_config::Config::load() {
            Ok(config) => {
                check_config(&mut report, &config, declared);
                // toxi-db speaks Postgres, MySQL and SQLite. Probing a url it
                // cannot open would report a working database as broken.
                if !declared && !config.database.url.is_empty() {
                    check_database(&mut report, &config.database.url);
                }
            }
            Err(e) => report.bad(
                "configuration",
                format!("{e}"),
                "toxi.toml could not be read; the application will fail the same way",
            ),
        }
    }

    let (warnings, problems) = report.print();
    println!();

    if problems > 0 {
        println!(
            "{}",
            format!("{problems} problem(s), {warnings} warning(s)").red()
        );
        std::process::exit(1);
    } else if warnings > 0 {
        println!("{}", format!("{warnings} warning(s)").yellow());
    } else {
        println!("{}", "all clear".green());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_password_is_not_printed() {
        assert_eq!(
            redact("postgres://alice:hunter2@db.example.com:5432/app"),
            "postgres://alice:***@db.example.com:5432/app"
        );
        assert_eq!(
            redact("postgres://alice@db.example.com/app"),
            "postgres://alice@db.example.com/app"
        );
        assert_eq!(redact("sqlite://./data.db"), "sqlite://./data.db");
    }

    #[test]
    fn a_placeholder_secret_is_a_problem_in_production() {
        let mut config = toxi_config::Config::default();
        config.app.environment = "production".into();
        config.security.jwt_secret = "change-me-in-production".into();

        let mut report = Report::new();
        check_config(&mut report, &config, false);

        let bad = report
            .findings
            .iter()
            .any(|(what, f)| what == "jwt secret" && matches!(f, Finding::Bad(..)));
        assert!(bad, "a placeholder secret in production must be a problem");
    }

    #[test]
    fn the_same_secret_is_only_a_warning_in_development() {
        let mut config = toxi_config::Config::default();
        config.app.environment = "development".into();
        config.security.jwt_secret = "change-me-in-production".into();

        let mut report = Report::new();
        check_config(&mut report, &config, false);

        let warned = report
            .findings
            .iter()
            .any(|(what, f)| what == "jwt secret" && matches!(f, Finding::Warn(..)));
        assert!(warned);
    }

    #[test]
    fn a_real_secret_passes() {
        let mut config = toxi_config::Config::default();
        config.security.jwt_secret = "a".repeat(48);
        let mut report = Report::new();
        check_config(&mut report, &config, false);
        assert!(report
            .findings
            .iter()
            .any(|(what, f)| what == "jwt secret" && matches!(f, Finding::Ok(_))));
    }
}
