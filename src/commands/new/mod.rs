//! `toxi new`: scaffolds a new project. Each submodule writes one part of it.

use colored::*;
use dialoguer::{theme::ColorfulTheme, Select};
use std::fs;
use std::path::Path;

mod boilerplate;
mod cargo_toml;
mod config_toml;
mod deployment;
mod main_rs;
mod microservice;
pub mod orm;
mod readme;
mod serverless;
mod test_file;

use boilerplate::create_boilerplate;
use cargo_toml::create_cargo_toml;
use config_toml::create_config_toml;
use deployment::create_deployment_doc;
use main_rs::create_main_rs;
use readme::create_readme;
use test_file::create_test_file;

#[derive(Debug, Clone, Copy)]
pub enum ProjectType {
    Fullstack,
    Api,
    Microservice,
    Serverless,
    /// HTTP and nothing else. No ORM, no migrations, no prescribed layout.
    Bare,
}

impl ProjectType {
    fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "fullstack" => Some(Self::Fullstack),
            "web" => Some(Self::Fullstack),
            "api" => Some(Self::Api),
            "minimal" => Some(Self::Api),
            "microservice" => Some(Self::Microservice),
            "serverless" => Some(Self::Serverless),
            "bare" => Some(Self::Bare),
            "byo" => Some(Self::Bare),
            _ => None,
        }
    }

    fn as_str(&self) -> &'static str {
        match self {
            Self::Fullstack => "Fullstack Application",
            Self::Api => "REST API",
            Self::Microservice => "Microservice",
            Self::Serverless => "Serverless Function",
            Self::Bare => "Bare HTTP Service",
        }
    }
}

/// Every value `--type` accepts, aliases included.
pub const PROJECT_TYPES: &[&str] = &[
    "fullstack", "web", "api", "minimal", "microservice", "serverless", "bare", "byo",
];

/// Every feature the toxi 4 facade has, which is what `--features` takes.
pub const FEATURES: &[&str] = &[
    "full", "minimal", "database", "sqlx-full", "auth", "auth-oauth2", "auth-redis", "queue",
    "queue-postgres", "queue-redis", "cache", "cache-redis", "realtime", "templates", "mail",
    "storage", "storage-s3", "security", "security-sanitize", "utils", "graphql", "plugin",
    "openapi", "tower-http-full", "multipart", "ws", "client", "grpc", "lambda", "serverless",
    "idle-exit", "http3", "webtransport", "acme", "tls-ring", "tls-aws-lc",
];

/// What to say when there is no terminal and no `--type`.
pub const NO_TERMINAL: &str = "\
No project type given and stdin is not a terminal, so there is nobody to ask.
Pass --type with one of: fullstack, api, microservice, serverless, bare
  (aliases: web = fullstack, minimal = api, byo = bare)

  toxi new my-app --type api";

/// Whether there is somebody on the other end of stdin.
fn is_interactive() -> bool {
    use std::io::IsTerminal;
    std::io::stdin().is_terminal()
}

/// `toxi new` with `--orm`. diesel, seaorm, sqlx and none are the bare
/// layout with that data layer; toxi-db is what api and the rest already use.
pub fn create_project_with_orm(
    name: &str,
    project_type: Option<String>,
    template: Option<String>,
    requested_features: &[String],
    serverless: Option<&str>,
    orm: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    let orm = orm
        .map(|o| {
            orm::Orm::parse(o).ok_or_else(|| format!("Unknown --orm `{o}`. Options: {}", orm::ORMS))
        })
        .transpose()?;
    let mut project_type = project_type;
    if let Some(o) = orm {
        let given = project_type.as_deref().or(template.as_deref()).and_then(ProjectType::from_str);
        match (o, given) {
            (orm::Orm::ToxiDb, None) => project_type = Some("api".into()),
            (orm::Orm::ToxiDb, Some(ProjectType::Bare)) => {
                return Err("--orm toxi-db is what --type api, fullstack and microservice use. \
                     Pick one of those, or leave --type off for api."
                    .into())
            }
            (orm::Orm::ToxiDb, Some(_)) => {}
            (_, None | Some(ProjectType::Bare)) => project_type = Some("bare".into()),
            (o, Some(t)) => {
                return Err(format!(
                    "--orm {} builds on the bare layout, and --type {} is built around toxi-db. \
                     Leave --type off, or use --type bare.",
                    o.label(),
                    t.as_str()
                )
                .into())
            }
        }
    }
    let requested_features: Vec<String> =
        requested_features.iter().map(|f| f.trim().to_string()).filter(|f| !f.is_empty()).collect();
    if let Some(bad) = requested_features.iter().find(|f| !FEATURES.contains(&f.as_str())) {
        return Err(format!("Unknown toxi feature `{bad}`. Options: {}", FEATURES.join(", ")).into());
    }
    let template = if orm.is_some() { None } else { template };
    println!(
        "{}",
        format!("Initializing new Toxi project: {}", name)
            .green()
            .bold()
    );

    let explicit_type = project_type
        .as_deref()
        .or(template.as_deref())
        .map(|value| {
            ProjectType::from_str(value).ok_or_else(|| {
                format!(
                    "Invalid project type/template `{value}`. Options: {}",
                    PROJECT_TYPES.join(", ")
                )
            })
        })
        .transpose()?;

    let p_type = match explicit_type {
        Some(p_type) => p_type,
        // A pipeline, a Dockerfile and a `docker build` all run without a
        // terminal, and there is nobody there to answer a menu.
        None if !is_interactive() => return Err(NO_TERMINAL.into()),
        None => {
            let selections = &[
                "Fullstack Application (Frontend + Backend)",
                "REST API (Backend only)",
                "Microservice (Minimal, specialized)",
                "Serverless Function (Event-driven)",
                "Bare HTTP Service (bring your own ORM and layout)",
            ];

            let selection = Select::with_theme(&ColorfulTheme::default())
                .with_prompt("Select project type")
                .default(0)
                .items(selections)
                .interact()?;

            match selection {
                0 => ProjectType::Fullstack,
                1 => ProjectType::Api,
                2 => ProjectType::Microservice,
                3 => ProjectType::Serverless,
                4 => ProjectType::Bare,
                _ => unreachable!(),
            }
        }
    };

    match serverless {
        None => {}
        Some("vercel") if matches!(p_type, ProjectType::Api | ProjectType::Fullstack | ProjectType::Bare) => {}
        Some("vercel") => {
            return Err("--serverless vercel works with --type api, fullstack or bare".into());
        }
        Some(other) => {
            return Err(format!(
                "Unknown platform `{other}` for --serverless. Options: vercel \
                 (for AWS Lambda use --type serverless)"
            )
            .into());
        }
    }

    println!("Creating {}...", p_type.as_str().cyan());

    // Create the project directory structure.
    fs::create_dir(name)?;
    let project_path = Path::new(name);
    let src_path = project_path.join("src");

    match p_type {
        ProjectType::Bare => {
            // Nothing prescribed. One source file and a test directory.
            fs::create_dir(&src_path)?;
            fs::create_dir(project_path.join("tests"))?;
        }
        ProjectType::Serverless => {
            // Serverless-native structure: handlers are isolated functions,
            // infra-as-code lives alongside source, no MVC boilerplate.
            fs::create_dir(&src_path)?;
            fs::create_dir(src_path.join("handlers"))?;
            fs::create_dir(src_path.join("core"))?;
            fs::create_dir(src_path.join("config"))?;
            fs::create_dir(project_path.join("tests"))?;
            fs::create_dir(project_path.join("infra"))?;
            fs::create_dir(project_path.join("infra").join("aws"))?;
            fs::create_dir(project_path.join("config"))?;
        }
        ProjectType::Microservice => {
            // Microservice: focused scope, event-driven, independent deployability.
            // No controllers/services/middleware/validators/policies, those are
            // REST API monolith patterns. Instead: handlers for HTTP, events for
            // async messaging, queues for consumers, core for domain logic.
            fs::create_dir(&src_path)?;
            fs::create_dir(src_path.join("handlers"))?;
            fs::create_dir(src_path.join("core"))?;
            fs::create_dir(src_path.join("events"))?;
            fs::create_dir(src_path.join("queues"))?;
            fs::create_dir(src_path.join("models"))?;
            fs::create_dir(src_path.join("config"))?;
            fs::create_dir(project_path.join("tests"))?;
            fs::create_dir(project_path.join("migrations"))?;
            fs::create_dir(project_path.join("seeds"))?;
        }
        _ => {
            // Fullstack / API: standard MVC-style structure.
            fs::create_dir(&src_path)?;
            fs::create_dir(src_path.join("models"))?;
            fs::create_dir(src_path.join("routes"))?;
            fs::create_dir(src_path.join("controllers"))?;
            fs::create_dir(src_path.join("services"))?;
            fs::create_dir(src_path.join("middleware"))?;
            fs::create_dir(src_path.join("validators"))?;
            fs::create_dir(src_path.join("jobs"))?;
            fs::create_dir(src_path.join("policies"))?;
            fs::create_dir(src_path.join("events"))?;
            fs::create_dir(src_path.join("utils"))?;
            fs::create_dir(src_path.join("config"))?;
            fs::create_dir(project_path.join("tests"))?;
            fs::create_dir(project_path.join("migrations"))?;
            fs::create_dir(project_path.join("seeds"))?;

            if matches!(p_type, ProjectType::Fullstack) {
                fs::create_dir(project_path.join("templates"))?;
                fs::create_dir(project_path.join("public"))?;
                fs::create_dir(project_path.join("public/css"))?;
                fs::create_dir(project_path.join("public/js"))?;
                fs::create_dir(project_path.join("public/images"))?;
            }
        }
    }

    create_test_file(project_path, p_type)?;

    create_cargo_toml(project_path, name, p_type)?;
    create_config_toml(project_path, p_type)?;
    create_main_rs(project_path, p_type)?;
    create_boilerplate(project_path, name, p_type)?;
    create_deployment_doc(project_path, name, p_type)?;
    create_readme(project_path, name, p_type)?;

    // .gitignore, keep secrets and build artefacts out of version control.
    let gitignore = r#"/target
Cargo.lock
*.db
*.log
.env
"#;
    fs::write(project_path.join(".gitignore"), gitignore)?;

    if let Some(o) = orm.filter(|o| o.is_foreign()) {
        orm::apply(project_path, o)?;
        println!("{}", format!("Data layer: {}. Migrations run with `toxi migrate`.", o.label()).cyan());
    }

    if serverless == Some("vercel") {
        make_vercel_ready(project_path)?;
    }

    if !requested_features.is_empty() {
        let manifest = project_path.join("Cargo.toml");
        let mut text = fs::read_to_string(&manifest)?;
        for feature in &requested_features {
            if let Some(changed) = crate::commands::vercel::add_toxi_feature(&text, feature) {
                text = changed;
            }
        }
        fs::write(&manifest, text)?;
        println!("{} {}", "toxi features turned on:".cyan(), requested_features.join(", "));
    }

    println!("\n{}", "Project created successfully!".green().bold());
    println!("\nNext steps:");
    println!("  cd {}", name);
    if !matches!(p_type, ProjectType::Bare) || orm.is_some_and(|o| o.is_foreign()) {
        println!("  toxi migrate");
    }
    println!("  toxi dev");

    Ok(())
}

/// Feature on, `main` switched over, `vercel.json` written, guide appended.
fn make_vercel_ready(path: &Path) -> std::io::Result<()> {
    use crate::commands::vercel;
    let manifest = path.join("Cargo.toml");
    if let Some(changed) = vercel::enable_feature(&fs::read_to_string(&manifest)?) {
        fs::write(&manifest, changed)?;
    }
    let main = path.join("src/main.rs");
    if let Some(changed) = vercel::patch_main(&fs::read_to_string(&main)?) {
        fs::write(&main, changed)?;
    }
    vercel::write_files(path)?;
    let guide = path.join("DEPLOYMENT.md");
    let mut text = fs::read_to_string(&guide).unwrap_or_default();
    text.push('\n');
    text.push_str(vercel::GUIDE);
    fs::write(guide, text)?;
    println!("{}", "Ready for Vercel: vercel.json written, main runs as a function there.".cyan());
    Ok(())
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod type_tests {
    use super::*;

    /// The message a CI run or a Dockerfile sees has to name the flag that
    /// fixes it and every value it takes.
    #[test]
    fn the_non_interactive_message_names_the_flag_and_the_values() {
        assert!(NO_TERMINAL.contains("--type"));
        for value in PROJECT_TYPES {
            assert!(
                NO_TERMINAL.contains(value),
                "`{value}` is accepted but not listed"
            );
        }
        assert!(NO_TERMINAL.contains("toxi new"));
    }

    /// Every value the message advertises has to parse.
    #[test]
    fn every_advertised_type_parses() {
        for value in PROJECT_TYPES {
            assert!(
                ProjectType::from_str(value).is_some(),
                "`{value}` is advertised but not accepted"
            );
            assert!(ProjectType::from_str(&value.to_uppercase()).is_some());
        }
        assert!(ProjectType::from_str("nonsense").is_none());
    }
}
