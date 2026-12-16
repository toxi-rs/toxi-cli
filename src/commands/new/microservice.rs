//! Microservice boilerplate — handlers, events, queues, core.

use std::fs;
use std::path::Path;

pub(super) fn create_microservice_boilerplate(path: &Path) -> std::io::Result<()> {
    // ── src/handlers/mod.rs ───────────────────────────────────────────
    fs::write(
        path.join("src/handlers/mod.rs"),
        r#"pub mod health;

use toxi::prelude::*;

pub fn routes(router: &mut Router) {
    router.get("/health", health::check);
    router.get("/api/v1/status", health::status);
}
"#,
    )?;

    // ── src/handlers/health.rs ───────────────────────────────────────
    fs::write(
        path.join("src/handlers/health.rs"),
        r#"use toxi::prelude::*;

pub async fn check(_req: Request) -> Result<Response> {
    Ok(Response::json_val(json!({"status": "ok"})))
}

pub async fn status(_req: Request) -> Result<Response> {
    Ok(Response::json_val(json!({
        "service": env!("CARGO_PKG_NAME"),
        "version": env!("CARGO_PKG_VERSION"),
        "status": "ok"
    })))
}
"#,
    )?;

    // ── src/core/mod.rs — domain logic ────────────────────────────────
    fs::write(
        path.join("src/core/mod.rs"),
        r#"// Domain types and business logic shared across handlers and events.
"#,
    )?;

    // ── src/events/mod.rs — message publishing / subscribing ──────────
    fs::write(
        path.join("src/events/mod.rs"),
        r#"// Event publishers and subscribers for async messaging.
// Examples: SQS, EventBridge, RabbitMQ, Kafka, NATS.
//
// pub mod order_events;
// pub mod notification_events;
"#,
    )?;

    // ── src/queues/mod.rs — message queue consumers ───────────────────
    fs::write(
        path.join("src/queues/mod.rs"),
        r#"use tracing::info;

/// Register and start background queue consumers.
/// Called once at service startup before the HTTP server binds.
pub async fn register() {
    info!("No queue consumers registered");
}

// Example consumer:
// pub async fn process_order_events() {
//     let mut rx = channel.subscribe("orders.created").await;
//     while let Some(msg) = rx.recv().await {
//         info!("Received order event: {:?}", msg);
//     }
// }
"#,
    )?;

    // ── src/models/mod.rs — data / domain models ──────────────────────
    fs::write(
        path.join("src/models/mod.rs"),
        r#"// Data models and ORM structs.
// Use `toxi make model <name> <field>:<type>` to scaffold.
"#,
    )?;

    // ── src/config/mod.rs — service config ────────────────────────────
    fs::write(
        path.join("src/config/mod.rs"),
        r#"// Microservice-specific configuration.
// Import and use shared config::Config from toxi.
pub use toxi::config::Config;
"#,
    )?;

    Ok(())
}
