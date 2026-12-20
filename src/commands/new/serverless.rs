//! Serverless boilerplate, handlers, core, infra-as-code, env configs.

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

    // ── src/handlers/api.rs, HTTP request handler ────────────────────
    fs::write(
        path.join("src/handlers/api.rs"),
        r#"use toxi::prelude::*;

/// HTTP API handler. The same function answers an API Gateway route, a
/// Function URL and `toxi dev`.
pub async fn handle(_req: Request) -> Result<Response> {
    Ok(Response::json_val(json!({
        "service": env!("CARGO_PKG_NAME"),
        "message": "Hello from the API handler"
    })))
}

/// Cheap enough to answer during a cold start.
pub async fn health(_req: Request) -> Result<Response> {
    Ok(Response::json_val(json!({"status": "ok"})))
}
"#,
    )?;

    // ── src/handlers/event.rs, Event-driven handler ──────────────────
    fs::write(
        path.join("src/handlers/event.rs"),
        r#"use serde::{Deserialize, Serialize};
use toxi::json::Value;

/// Example domain event carried on an SQS message body.
#[derive(Debug, Deserialize, Serialize)]
pub struct OrderCreated {
    pub order_id: String,
    pub amount: f64,
    pub currency: String,
}

/// Entry point for TOXI_HANDLER=event. The payload is whatever the trigger
/// sends: an SQS batch, an EventBridge envelope, a raw JSON document.
///
/// Returning Err marks the invocation failed, which is what tells the
/// trigger to retry or to send the message to its dead-letter queue.
pub async fn invoke(event: Value) -> Result<Value, String> {
    let records = event.get("Records").and_then(Value::as_array);

    match records {
        // SQS or Kinesis batch.
        Some(records) => {
            let mut failures = Vec::new();
            for record in records {
                let id = record
                    .get("messageId")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                let body = record.get("body").and_then(Value::as_str).unwrap_or("{}");
                match serde_json::from_str::<OrderCreated>(body) {
                    Ok(order) => handle_order(order).await?,
                    Err(e) => {
                        tracing::error!("message {id} is not an OrderCreated: {e}");
                        failures.push(serde_json::json!({"itemIdentifier": id}));
                    }
                }
            }
            // Partial batch response: only the bad messages come back.
            // Turn on ReportBatchItemFailures for this to be honoured.
            Ok(serde_json::json!({"batchItemFailures": failures}))
        }
        None => {
            let order: OrderCreated = serde_json::from_value(event)
                .map_err(|e| format!("payload is not an OrderCreated: {e}"))?;
            handle_order(order).await?;
            Ok(Value::Null)
        }
    }
}

async fn handle_order(order: OrderCreated) -> Result<(), String> {
    tracing::info!(
        "processing order {}: {} {}",
        order.order_id,
        order.amount,
        order.currency,
    );
    Ok(())
}
"#,
    )?;

    // ── src/handlers/cron.rs, Scheduled / CRON handler ───────────────
    fs::write(
        path.join("src/handlers/cron.rs"),
        r#"use toxi::json::Value;

/// Entry point for TOXI_HANDLER=cron, driven by EventBridge Scheduler.
/// The payload carries the schedule's own input, if it was given one.
pub async fn invoke(event: Value) -> Result<Value, String> {
    let name = event
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("scheduled task");
    tracing::info!("{name} running");
    Ok(serde_json::json!({"ok": true}))
}
"#,
    )?;

    // ── src/core/mod.rs, shared domain logic ─────────────────────────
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

    // ── src/config/mod.rs, environment-aware config ──────────────────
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

    // ── Dockerfile, the image Lambda runs ─────────────────────────────
    let dockerfile = format!(
        r#"# Lambda container image. Build: docker build -t {name} .
# Test it with the runtime interface emulator the base image ships:
#   docker run --rm -p 9000:8080 {name}
#   curl -XPOST http://localhost:9000/2015-03-31/functions/function/invocations \
#     -d '{{"version":"2.0","rawPath":"/api/hello","requestContext":{{"http":{{"method":"GET"}}}}}}'

FROM rust:1-bookworm AS builder
RUN apt-get update \
 && apt-get install -y --no-install-recommends musl-tools \
 && rm -rf /var/lib/apt/lists/* \
 && rustup target add x86_64-unknown-linux-musl
WORKDIR /build
COPY . .
# dist, not release: one codegen unit and fat LTO, which is worth it on a
# binary that is paged in on every cold start.
RUN cargo build --profile dist --target x86_64-unknown-linux-musl

FROM public.ecr.aws/lambda/provided:al2023
# The base image runs ${{LAMBDA_RUNTIME_DIR}}/bootstrap and nothing else.
COPY --from=builder /build/target/x86_64-unknown-linux-musl/dist/{name} ${{LAMBDA_RUNTIME_DIR}}/bootstrap
ENV TOXI_HANDLER=api
CMD ["handler"]
"#
    );
    fs::write(path.join("Dockerfile"), dockerfile)?;

    // ── .dockerignore ─────────────────────────────────────────────────
    fs::write(
        path.join(".dockerignore"),
        r#"target
.git
.env
infra
"#,
    )?;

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
