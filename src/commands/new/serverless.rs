//! Serverless boilerplate — handlers, core, infra-as-code, env configs.

use std::fs;
use std::path::Path;

const TERRAFORM_MAIN_TF: &str = include_str!("../../templates/serverless/main.tf");

pub(super) fn create_serverless_boilerplate(path: &Path, name: &str) -> std::io::Result<()> {
    // ── src/handlers/mod.rs ────────────────────────────────────────────
    fs::write(
        path.join("src/handlers/mod.rs"),
        r#"pub mod api;
pub mod event;
pub mod cron;
"#,
    )?;

    // ── src/handlers/api.rs — HTTP request handler ────────────────────
    fs::write(
        path.join("src/handlers/api.rs"),
        r#"use toxi::prelude::*;

/// HTTP API handler — deploy as Lambda Function URL, API Gateway, etc.
/// Accessible locally at GET /api/hello
pub async fn handle(_req: Request) -> Result<Response> {
    Ok(Response::json_val(json!({
        "service": "toxi-serverless",
        "message": "Hello from the API handler"
    })))
}
"#,
    )?;

    // ── src/handlers/event.rs — Event-driven handler ──────────────────
    fs::write(
        path.join("src/handlers/event.rs"),
        r#"use serde::{Deserialize, Serialize};

/// Example domain event consumed from SQS / EventBridge / Kafka.
#[derive(Debug, Deserialize, Serialize)]
pub struct OrderCreated {
    pub order_id: String,
    pub amount: f64,
    pub currency: String,
}

/// Event handler — triggered asynchronously by a message bus.
/// In production this is invoked by a Lambda event-source mapping.
pub async fn handle_event(event: OrderCreated) -> Result<(), String> {
    tracing::info!(
        "Processing order {}: {} {}",
        event.order_id,
        event.amount,
        event.currency,
    );
    Ok(())
}
"#,
    )?;

    // ── src/handlers/cron.rs — Scheduled / CRON handler ───────────────
    fs::write(
        path.join("src/handlers/cron.rs"),
        r#"/// Scheduled task handler — triggered by EventBridge Scheduler / cron().
/// In production each cron expression maps to its own Lambda invocation.
pub async fn handle_scheduled() -> Result<(), String> {
    tracing::info!("Scheduled task running");
    Ok(())
}
"#,
    )?;

    // ── src/core/mod.rs — shared domain logic ─────────────────────────
    fs::write(
        path.join("src/core/mod.rs"),
        r#"// Shared business logic, domain types, and helpers.
// Handlers import from here instead of duplicating code.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthStatus {
    pub status: String,
    pub version: String,
}

impl Default for HealthStatus {
    fn default() -> Self {
        Self {
            status: "ok".into(),
            version: env!("CARGO_PKG_VERSION").into(),
        }
    }
}
"#,
    )?;

    // ── src/config/mod.rs — environment-aware config ──────────────────
    fs::write(
        path.join("src/config/mod.rs"),
        r#"use toxi::config::Config;
use std::env;

/// Load configuration with environment-aware overrides.
/// Tries `config/{ENV}.toml` first, falls back to `toxi.toml`.
pub fn load() -> Config {
    let env_name = env::var("TOXI_ENV").unwrap_or_else(|_| "dev".into());

    let config_path = format!("config/{}.toml", env_name);
    if std::path::Path::new(&config_path).exists() {
        Config::load_from(&config_path).unwrap_or_default()
    } else {
        Config::load().unwrap_or_default()
    }
}
"#,
    )?;

    // ── infra/aws/main.tf ─────────────────────────────────────────────
    let tf_content = TERRAFORM_MAIN_TF.replace("PROJECT_NAME", name);
    fs::write(path.join("infra/aws/main.tf"), tf_content)?;

    // ── infra/aws/variables.tf ────────────────────────────────────────
    fs::write(
        path.join("infra/aws/variables.tf"),
        r#"variable "environment" {
  description = "Deployment environment (dev, staging, prod)"
  type        = string
  default     = "dev"
}

variable "tags" {
  description = "Common resource tags"
  type        = map(string)
  default = {
    Terraform   = "true"
    Framework   = "toxi"
  }
}
"#,
    )?;

    // ── infra/cloudflare/wrangler.toml ────────────────────────────────
    let wrangler_content = format!(
        r#"name = "{}"
main = "src/main.rs"
compatibility_date = "2025-01-01"

[build]
command = "cargo build --release --target wasm32-wasi"
watch_dir = "src"

[[build.assets]]
pattern = "*.wasm"
"#,
        name
    );
    fs::write(path.join("infra/cloudflare/wrangler.toml"), wrangler_content)?;

    // ── config/dev.toml, staging.toml, prod.toml ──────────────────────
    let env_configs = [
        ("dev.toml",
         r#"[server]
host = "127.0.0.1"
port = 8080

[env]
LOG_LEVEL = "debug"
"#,
        ),
        ("staging.toml",
         r#"[server]
host = "0.0.0.0"
port = 8080

[provider]
region = "eu-west-1"

[env]
LOG_LEVEL = "info"
"#,
        ),
        ("prod.toml",
         r#"[server]
host = "0.0.0.0"
port = 8080

[provider]
region = "us-east-1"

[handlers.api]
memory = 1024
timeout = 30

[handlers.event_processor]
memory = 2048
timeout = 120

[env]
LOG_LEVEL = "warn"
"#,
        ),
    ];

    for (name, content) in &env_configs {
        fs::write(path.join("config").join(name), content)?;
    }

    // ── .env.example ──────────────────────────────────────────────────
    fs::write(
        path.join(".env.example"),
        r#"TOXI_ENV=dev
LOG_LEVEL=debug
# AWS_ACCESS_KEY_ID=
# AWS_SECRET_ACCESS_KEY=
# AWS_REGION=us-east-1
# DATABASE_URL=postgres://...
# REDIS_URL=redis://...
"#,
    )?;

    Ok(())
}
