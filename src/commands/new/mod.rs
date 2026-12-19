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

pub fn create_project(
    name: &str,
    project_type: Option<String>,
    template: Option<String>,
    requested_features: &[String],
) -> Result<(), Box<dyn std::error::Error>> {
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
            ProjectType::from_str(value).ok_or(
                "Invalid project type/template. Options: fullstack, web, api, minimal, microservice, serverless, bare",
            )
        })
        .transpose()?;

    let p_type = if let Some(p_type) = explicit_type {
        p_type
    } else {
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
    };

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
            fs::create_dir(project_path.join("infra").join("cloudflare"))?;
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
            fs::create_dir(src_path.join("utils"))?;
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

    if !requested_features.is_empty() {
        println!(
            "{} {}",
            "Requested feature flags recorded but not scaffolded automatically:".yellow(),
            requested_features.join(", ")
        );
    }

    println!("\n{}", "Project created successfully!".green().bold());
    println!("\nNext steps:");
    println!("  cd {}", name);
    if !matches!(p_type, ProjectType::Bare) {
        println!("  toxi migrate");
    }
    println!("  toxi dev");

    Ok(())
}

#[cfg(test)]
mod tests;
