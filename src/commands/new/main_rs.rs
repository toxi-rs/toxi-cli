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
// Independently deployable, configured from the environment, and a client
// to the services behind it as well as a server to the ones in front.
//
// ── Boot sequence ─────────────────────────────────────────────────────
//   Config  ──>  Clients  ──>  Router  ──>  Middleware  ──>  Server
// ──────────────────────────────────────────────────────────────────────

use std::time::Duration;

use toxi::prelude::*;
use tracing::info;

mod handlers;
mod core;
mod events;
mod queues;
mod models;
mod config;
mod clients;
mod health;

#[tokio::main]
async fn main() -> Result<()> {
    config::init_tracing();

    // ── 1. Config ──────────────────────────────────────────────────────
    let settings = config::Settings::from_env()?;

    // ── 2. Clients ─────────────────────────────────────────────────────
    // Built once at boot. A client built per request opens a connection
    // per request, which is how a service gets slower under load.
    let clients = clients::Clients::connect(&settings)?;

    // Consumers start before the port opens, so nothing is accepted that
    // the service cannot finish.
    queues::register().await;

    // ── 3. Router ──────────────────────────────────────────────────────
    let mut router = Router::new();
    health::routes(&mut router);
    handlers::routes(&mut router, clients);

    // ── 4. Middleware ──────────────────────────────────────────────────
    // RequestIdLayer outside the logger, so every access line carries the
    // id, and so handlers can read it and pass it on.
    let service = ServiceBuilder::new()
        .layer(RequestIdLayer::new())
        .layer(LoggerLayer)
        .service(router);

    // Readiness starts failing the moment SIGTERM lands, while the socket
    // stays open for drain_delay. That pair is what makes a rolling
    // restart invisible: the load balancer sees the failing probe and
    // routes away before the listener closes.
    health::fail_readiness_on_sigterm();

    // ── 5. Server ──────────────────────────────────────────────────────
    info!(addr = %settings.addr, "listening");
    Server::new(service)
        .drain_delay(Duration::from_secs(settings.drain_seconds))
        .shutdown_timeout(Duration::from_secs(settings.shutdown_seconds))
        .listen(settings.addr.as_str())
        .await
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
            r#"// Toxi serverless function.
//
// One binary, three entry points. TOXI_HANDLER picks which one the sandbox
// is running, so the same image backs an HTTP function, a queue consumer and
// a scheduled task.
//
//   TOXI_HANDLER=api    (default)  API Gateway, Function URL or ALB
//   TOXI_HANDLER=event             SQS, EventBridge, Kafka
//   TOXI_HANDLER=cron              EventBridge Scheduler
//
// Run it locally and it serves HTTP on the configured port instead.

mod handlers;
mod core;
mod config;

use toxi::prelude::*;

/// Routes for the HTTP handler. Shared by the Lambda path and local dev so
/// the two cannot drift.
fn router() -> Router {
    let mut router = Router::new();
    router.get("/health", handlers::api::health);
    router.get("/api/hello", handlers::api::handle);
    router
}

// One thread. A function sandbox runs one invocation at a time, and every
// extra thread is an allocator arena the sandbox pays for.
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .with_target(false)
        .init();

    if toxi::serverless::in_lambda() {
        let which = std::env::var("TOXI_HANDLER").unwrap_or_else(|_| "api".into());
        return match which.as_str() {
            "api" => toxi::serverless::serve(router()).await,
            "event" => toxi::serverless::serve_events(handlers::event::invoke).await,
            "cron" => toxi::serverless::serve_events(handlers::cron::invoke).await,
            other => {
                let msg = format!("TOXI_HANDLER={other} is not one of api, event, cron");
                toxi::serverless::report_init_error(&msg).await;
                Err(Error::InternalServerError(msg))
            }
        };
    }

    let config = config::load();
    let addr = format!("{}:{}", config.server.host, config.server.port);
    tracing::info!("local server on http://{addr}");

    // One accept loop locally too, so what you test is what deploys.
    Server::new(router()).workers(1).listen(addr.as_str()).await
}
"#
        }
    };

    fs::write(path.join("src/main.rs"), content)
}
