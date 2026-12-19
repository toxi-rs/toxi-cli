//! src/main.rs for the generated project.

use super::ProjectType;
use std::fs;
use std::path::Path;

pub(super) fn create_main_rs(path: &Path, p_type: ProjectType) -> std::io::Result<()> {
    let content = match p_type {
        ProjectType::Fullstack => {
            r#"// Application entry point.
//
// This loads configuration, registers routes, applies middleware,
// and starts the HTTP server, in that order.
//
// ── Boot sequence ─────────────────────────────────────────────────────
//   Config  ──>  Router  ──>  Middleware  ──>  Server
// ──────────────────────────────────────────────────────────────────────
//
// Two styles are supported:
//
//   1. Application builder (recommended):
//        Application::new(config)  →  app.router_mut().get(...)  →  app.run()
//
//   2. Manual (drop-in replacement, same APIs as before):
//        Router::new()  →  router.get(...)  →  Server::new(router).listen(addr)
//
// Both produce the same result. Mix and match freely.

use toxi::prelude::*;
use toxi::template::serve_static;

// Each module maps to a directory under `src/`.
// Use `toxi make <kind> <name>` to scaffold new modules.
mod routes;
mod controllers;
mod middleware;
mod models;
mod services;
mod validators;
mod jobs;
mod policies;
mod events;

#[tokio::main]
async fn main() -> Result<()> {
    // ── 1. Config ──────────────────────────────────────────────────────
    // Load configuration from toxi.toml, .env, and OS env overrides.
    let config = Config::load()
        .map_err(|e| Error::InternalServerError(e.to_string()))?;

    // ── 2. Router ──────────────────────────────────────────────────────
    // Application coordinates the boot sequence automatically.
    // It reads server.host / server.port from Config when you call run().
    let mut app = Application::new(config);
    routes::register(app.router_mut());

    // Serve static files from `public/` as a catch-all fallback.
    //   GET /css/style.css    ->  public/css/style.css
    //   GET /images/toxi.svg  ->  public/images/toxi.svg
    app.router_mut().get("/*", serve_static);

    // ── 3. Middleware ──  4. Server ────────────────────────────────────
    // To apply middleware (e.g. Logger), extract the router first:
    //   let router = app.into_router();
    //   let server = Server::new(Logger::new(router));
    //
    // For simple cases without middleware, app.run() is all you need:
    println!("Server running on http://{}:{}",
        app.config().server.host, app.config().server.port);
    app.run().await
}
"#
        }
        ProjectType::Microservice => {
            r#"// Microservice entry point.
//
// Focused, independently-deployable service with HTTP handlers,
// event consumers, and queue workers. No MVC boilerplate.
//
// ── Boot sequence ─────────────────────────────────────────────────────
//   Config  ──>  Router  ──>  Middleware  ──>  Server
// ──────────────────────────────────────────────────────────────────────

use toxi::prelude::*;
use tracing::info;

mod handlers;
mod core;
mod events;
mod queues;
mod models;
mod config;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .init();

    // ── 1. Config ──────────────────────────────────────────────────────
    let config = Config::load()
        .map_err(|e| Error::InternalServerError(e.to_string()))?;

    // Start background queue consumers before accepting HTTP traffic.
    queues::register().await;

    // ── 2. Router ──────────────────────────────────────────────────────
    let mut app = Application::new(config);
    handlers::routes(app.router_mut());

    // ── 3. Middleware ──  4. Server ────────────────────────────────────
    info!("Microservice listening on http://{}:{}",
        app.config().server.host, app.config().server.port);
    app.run().await
}
"#
        }
        ProjectType::Api => {
            r#"// API service entry point.
//
// ── Boot sequence ─────────────────────────────────────────────────────
//   Config  ──>  Router  ──>  Middleware  ──>  Server
// ──────────────────────────────────────────────────────────────────────
//
// Application builder (recommended):
//   Application::new(config)  →  app.router_mut().get(...)  →  app.run()
//
// Manual equivalent (still works):
//   Router::new()  →  router.get(...)  →  Server::new(router).listen(addr)

use toxi::prelude::*;

mod routes;
mod controllers;
mod middleware;
mod models;
mod services;
mod validators;
mod jobs;
mod policies;
mod events;

#[tokio::main]
async fn main() -> Result<()> {
    // ── 1. Config ──────────────────────────────────────────────────────
    let config = Config::load()
        .map_err(|e| Error::InternalServerError(e.to_string()))?;
    let host = config.server.host.clone();
    let port = config.server.port;

    // ── 2. Router ──────────────────────────────────────────────────────
    let mut app = Application::new(config);
    routes::register(app.router_mut());

    // ── 3. Middleware ──  4. Server ────────────────────────────────────
    // With middleware: let router = app.into_router();
    //                 Server::new(Logger::new(router)).listen(addr).await
    //
    // Without middleware, app.run() reads host/port from Config:
    println!("Server running on http://{host}:{port}");
    app.run().await
}
"#
        }
        ProjectType::Bare => {
            r#"// Entry point.
//
// Toxi is the HTTP layer here and nothing else. No ORM, no migrations,
// no prescribed directory tree. Add the data layer you want and call it
// from a handler.

use toxi::prelude::*;

#[derive(Debug, thiserror::Error)]
enum AppError {
    #[error("no widget {0}")]
    Missing(u64),
}

// Your errors answer with the status you choose. Delete this when you
// have real ones.
impl From<AppError> for Error {
    fn from(err: AppError) -> Self {
        match err {
            AppError::Missing(_) => Error::NotFound(err.to_string()),
        }
    }
}

// A handler that cannot fail returns the response.
async fn health() -> Response {
    Response::json_val(json!({"status": "ok"}))
}

// A handler with its own error type returns it. No conversion at the
// call site, no framework error in the signature.
async fn widget() -> Result<Response, AppError> {
    Err(AppError::Missing(1))
}

// A handler that talks to a library Toxi has never heard of returns
// AnyResult, and `?` works on whatever that library hands back.
async fn scratch() -> AnyResult<Response> {
    let body = std::fs::read_to_string("Cargo.toml")?;
    Ok(Response::text(body.lines().take(1).collect::<String>()))
}

#[tokio::main]
async fn main() -> Result<()> {
    let config = Config::load()
        .map_err(|e| Error::InternalServerError(e.to_string()))?;

    let mut app = Application::new(config);
    app.router_mut().get("/health", health);
    app.router_mut().get("/widget", widget);
    app.router_mut().get("/scratch", scratch);

    println!("Server running on http://{}:{}",
        app.config().server.host, app.config().server.port);
    app.run().await
}
"#
        }
        ProjectType::Serverless => {
            r#"// Toxi Serverless Function, entry point.
//
// Handlers live in src/handlers/, each file can be independently deployed.
// main() is for local development only; production uses TOXI_SERVERLESS=1
// and a cloud runtime adapter (Lambda custom runtime, etc.).
//
// ── Boot sequence ─────────────────────────────────────────────────────
//   Config  ──>  Router  ──>  Middleware  ──>  Server
// ──────────────────────────────────────────────────────────────────────

mod handlers;
mod core;
mod config;

use toxi::prelude::*;
use tracing::info;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .init();

    // Production mode: the cloud runtime adapter is expected to invoke
    // handlers::api::handle or other handler fns directly. We just block.
    if std::env::var("TOXI_SERVERLESS").is_ok() {
        info!("Serverless function initialised, waiting for runtime adapter");
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
        }
    }

    info!("Starting local development server");

    // ── 2. Router ──────────────────────────────────────────────────────
    let config = toxi::config::Config::default();
    let mut app = Application::new(config);

    // Mount each HTTP handler under its route for local testing.
    app.router_mut().get("/api/hello", handlers::api::handle);

    // Event and cron handlers have no HTTP trigger locally;
    // call them from tests or via the tinker REPL.

    // ── 3. Middleware ──  4. Server ────────────────────────────────────
    app.run().await
}
"#
        }
    };

    fs::write(path.join("src/main.rs"), content)
}
