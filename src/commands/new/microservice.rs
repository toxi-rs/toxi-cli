//! Microservice boilerplate: handlers, health, clients, events, queues, core.

use std::fs;
use std::path::Path;

pub(super) fn create_microservice_boilerplate(path: &Path, name: &str) -> std::io::Result<()> {
    write_handlers(path)?;
    write_health(path)?;
    write_clients(path)?;
    write_config(path)?;
    write_rest(path)?;
    write_deploy(path, name)?;
    Ok(())
}

fn write_handlers(path: &Path) -> std::io::Result<()> {
    fs::write(
        path.join("src/handlers/mod.rs"),
        r#"pub mod status;

use toxi::prelude::*;

use crate::clients::Clients;

pub fn routes(router: &mut Router, clients: Clients) {
    router.get("/api/v1/status", status::status);

    // Handlers that call another service take the clients by value, built
    // once at boot. Cloning a client shares its connection.
    let upstream = clients.clone();
    router.get("/api/v1/upstream", move |req: Request| {
        let upstream = upstream.clone();
        async move { status::upstream(req, upstream).await }
    });
}
"#,
    )?;

    fs::write(
        path.join("src/handlers/status.rs"),
        r#"use toxi::prelude::*;

use crate::clients::Clients;

pub async fn status(_req: Request) -> Result<Response> {
    Ok(Response::json_val(json!({
        "service": env!("CARGO_PKG_NAME"),
        "version": env!("CARGO_PKG_VERSION"),
    })))
}

/// A call to a service behind this one, carrying the request id across the
/// hop so both sides log the same string.
pub async fn upstream(req: Request, clients: Clients) -> Result<Response> {
    let rid = req
        .extensions()
        .get::<RequestId>()
        .map(|id| id.as_str().to_string())
        .unwrap_or_default();

    let answer = clients.call_upstream(&rid).await?;

    Ok(Response::json_val(json!({
        "request_id": rid,
        "upstream": answer,
    })))
}
"#,
    )
}

fn write_health(path: &Path) -> std::io::Result<()> {
    fs::write(
        path.join("src/health.rs"),
        r#"//! Liveness and readiness. They answer different questions.
//!
//!   /healthz  can this process still work? A failing liveness probe gets
//!             the container killed, so it says nothing about dependencies:
//!             a database outage must not restart every pod at once.
//!
//!   /readyz   should this instance be sent traffic right now? This one
//!             does look at dependencies, and it starts failing the moment
//!             a shutdown is signalled, so the load balancer routes away
//!             before the listener closes.

use std::sync::atomic::{AtomicBool, Ordering};

use toxi::prelude::*;

static READY: AtomicBool = AtomicBool::new(true);

pub fn routes(router: &mut Router) {
    router.get("/healthz", healthz);
    router.get("/readyz", readyz);
}

async fn healthz(_req: Request) -> Response {
    Response::json_val(json!({"status": "ok"}))
}

async fn readyz(_req: Request) -> Response {
    if !READY.load(Ordering::Relaxed) {
        // A 503 here is the endpoint working, not the service failing, so
        // it is a response and not an error: an error would log every
        // probe during a drain at ERROR level.
        return Response::json_val(json!({"ready": false, "reason": "draining"}))
            .with_status(StatusCode::SERVICE_UNAVAILABLE);
    }
    // Check what this instance needs to serve a request: a connection
    // pool, a cache, a warm index. Not every service it ever calls.
    Response::json_val(json!({"ready": true}))
}

/// Mark this instance out of rotation. Call it when a dependency this
/// service cannot serve without goes away, and again when it comes back.
pub fn set_ready(ready: bool) {
    READY.store(ready, Ordering::Relaxed);
}

/// Start failing readiness as soon as a shutdown is signalled.
pub fn fail_readiness_on_sigterm() {
    tokio::spawn(async {
        #[cfg(unix)]
        {
            let mut term =
                match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
                    Ok(term) => term,
                    Err(e) => {
                        tracing::error!("no SIGTERM handler: {e}");
                        return;
                    }
                };
            tokio::select! {
                _ = term.recv() => {}
                _ = tokio::signal::ctrl_c() => {}
            }
        }
        #[cfg(not(unix))]
        let _ = tokio::signal::ctrl_c().await;

        set_ready(false);
        tracing::info!("shutdown signalled, readiness off");
    });
}
"#,
    )
}

fn write_clients(path: &Path) -> std::io::Result<()> {
    fs::write(
        path.join("src/clients.rs"),
        r#"//! Outbound calls.
//!
//! Every call out gets a deadline. A call with no deadline turns a slow
//! dependency into a slow service, and a slow service into a queue of
//! requests that outlives the outage.

use std::time::Duration;

use toxi::prelude::*;

use crate::config::Settings;

#[derive(Clone)]
pub struct Clients {
    // Add a client per service this one talks to.
    //
    // gRPC, with the `grpc` feature on toxi:
    //   pub catalog: toxi::grpc::GrpcClient,
    upstream: String,
    timeout: Duration,
}

impl Clients {
    pub fn connect(settings: &Settings) -> Result<Self> {
        Ok(Self {
            // toxi::grpc::GrpcClient::new(&settings.catalog_addr)?
            //     .timeout(Duration::from_millis(settings.upstream_timeout_ms)),
            upstream: settings.upstream_addr.clone(),
            timeout: Duration::from_millis(settings.upstream_timeout_ms),
        })
    }

    /// Replace this with the call this service actually makes. The shape is
    /// the point: a deadline, a retry only on the errors that mean "try
    /// again", and the request id passed along.
    pub async fn call_upstream(&self, request_id: &str) -> Result<Value> {
        retry_once(|| async {
            // self.catalog.unary_with(PATH, &msg, &metadata).await
            let _ = (&self.upstream, self.timeout, request_id);
            Ok(json!({"note": "no upstream configured"}))
        })
        .await
    }
}

/// Retry once, and only on the failures that another attempt can fix.
///
/// A timeout is not one of them: retrying a slow dependency doubles the
/// time the caller waits and doubles the load on the thing that is already
/// struggling. Connection refused is, because the next attempt may land on
/// a different instance.
pub async fn retry_once<T, F, Fut>(call: F) -> Result<T>
where
    F: Fn() -> Fut,
    Fut: std::future::Future<Output = Result<T>>,
{
    match call().await {
        Ok(value) => Ok(value),
        Err(Error::ServiceUnavailable(first)) if !first.contains("timed out") => {
            tracing::warn!(error = %first, "upstream unavailable, retrying once");
            tokio::time::sleep(Duration::from_millis(50)).await;
            call().await
        }
        Err(e) => Err(e),
    }
}
"#,
    )
}

fn write_config(path: &Path) -> std::io::Result<()> {
    fs::write(
        path.join("src/config/mod.rs"),
        r#"//! Configuration, from the environment.
//!
//! A container gets its settings from env vars, so that is where these come
//! from, with `toxi.toml` behind them for local runs.

use toxi::prelude::*;

pub struct Settings {
    pub addr: String,
    pub upstream_addr: String,
    pub upstream_timeout_ms: u64,
    /// Seconds to keep accepting after a shutdown signal.
    pub drain_seconds: u64,
    /// Seconds to wait for in-flight requests once the listener closes.
    pub shutdown_seconds: u64,
}

impl Settings {
    pub fn from_env() -> Result<Self> {
        let config = Config::load().unwrap_or_default();

        Ok(Self {
            // SERVER_HOST and SERVER_PORT already override the file. In a
            // container SERVER_HOST has to be 0.0.0.0 or nothing outside
            // can reach the port.
            addr: format!("{}:{}", config.server.host, config.server.port),
            upstream_addr: env("UPSTREAM_ADDR", "127.0.0.1:9000"),
            upstream_timeout_ms: env_num("UPSTREAM_TIMEOUT_MS", 1000),
            drain_seconds: env_num("DRAIN_SECONDS", 5),
            shutdown_seconds: env_num("SHUTDOWN_SECONDS", 25),
        })
    }
}

fn env(key: &str, fallback: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| fallback.to_string())
}

fn env_num(key: &str, fallback: u64) -> u64 {
    std::env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(fallback)
}

/// One line per event, JSON when `LOG_FORMAT=json`, which is what a log
/// collector wants and what a terminal does not.
pub fn init_tracing() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| "info".into());

    if std::env::var("LOG_FORMAT").as_deref() == Ok("json") {
        tracing_subscriber::fmt().json().with_env_filter(filter).init();
    } else {
        tracing_subscriber::fmt().with_env_filter(filter).init();
    }
}
"#,
    )
}

fn write_rest(path: &Path) -> std::io::Result<()> {
    fs::write(
        path.join("src/core/mod.rs"),
        r#"// Domain types and business logic shared across handlers and events.
"#,
    )?;

    fs::write(
        path.join("src/events/mod.rs"),
        r#"// Event publishers and subscribers for async messaging.
// Examples: SQS, EventBridge, RabbitMQ, Kafka, NATS.
//
// pub mod order_events;
// pub mod notification_events;
"#,
    )?;

    fs::write(
        path.join("src/queues/mod.rs"),
        r#"use tracing::info;

/// Register and start background queue consumers.
/// Called once at service startup before the HTTP server binds.
pub async fn register() {
    info!("no queue consumers registered");
}

// Example consumer:
// pub async fn process_order_events() {
//     let mut rx = channel.subscribe("orders.created").await;
//     while let Some(msg) = rx.recv().await {
//         info!("received order event: {:?}", msg);
//     }
// }
"#,
    )?;

    fs::write(
        path.join("src/models/mod.rs"),
        r#"// Data models and ORM structs.
// Use `toxi make model <name> <field>:<type>` to scaffold.
"#,
    )
}

fn write_deploy(path: &Path, name: &str) -> std::io::Result<()> {
    let dockerfile = format!(
        r#"FROM rust:1-bookworm AS builder
RUN apt-get update \
 && apt-get install -y --no-install-recommends musl-tools \
 && rm -rf /var/lib/apt/lists/* \
 && rustup target add x86_64-unknown-linux-musl
WORKDIR /build
COPY . .
RUN cargo build --profile dist --target x86_64-unknown-linux-musl \
 && cp target/x86_64-unknown-linux-musl/dist/{name} /build/service

FROM gcr.io/distroless/static-debian12:nonroot
COPY --from=builder /build/service /service
# The default bind is loopback, which answers nothing from outside the
# container.
ENV SERVER_HOST=0.0.0.0 SERVER_PORT=8080 TOXI_ENV=production LOG_FORMAT=json
EXPOSE 8080
USER nonroot:nonroot
# No shell in the image, so the service is pid 1 and SIGTERM reaches it.
ENTRYPOINT ["/service"]
"#
    );
    fs::write(path.join("Dockerfile"), dockerfile)?;

    fs::write(
        path.join(".dockerignore"),
        "target\n.git\n.env\nk8s\n",
    )?;

    let manifest = format!(
        r#"# Rolling restart without dropped requests needs three things to line up:
# a readiness probe that fails first, a terminationGracePeriod longer than
# the drain, and DRAIN_SECONDS longer than the probe interval.
apiVersion: apps/v1
kind: Deployment
metadata:
  name: {name}
spec:
  replicas: 2
  selector:
    matchLabels: {{ app: {name} }}
  template:
    metadata:
      labels: {{ app: {name} }}
    spec:
      terminationGracePeriodSeconds: 40
      securityContext:
        runAsNonRoot: true
        runAsUser: 65532
      containers:
        - name: {name}
          image: {name}:latest
          ports:
            - containerPort: 8080
          env:
            - name: SERVER_HOST
              value: "0.0.0.0"
            - name: SERVER_PORT
              value: "8080"
            - name: LOG_FORMAT
              value: "json"
            - name: DRAIN_SECONDS
              value: "5"
            - name: SHUTDOWN_SECONDS
              value: "25"
          securityContext:
            allowPrivilegeEscalation: false
            readOnlyRootFilesystem: true
            capabilities:
              drop: [ALL]
          # Liveness restarts the container, so it only asks whether the
          # process is stuck. It must not look at dependencies.
          livenessProbe:
            httpGet: {{ path: /healthz, port: 8080 }}
            periodSeconds: 10
            failureThreshold: 3
          # Readiness takes the pod out of the Service. This one may look
          # at dependencies, and it fails as soon as SIGTERM lands.
          readinessProbe:
            httpGet: {{ path: /readyz, port: 8080 }}
            periodSeconds: 2
            failureThreshold: 2
          resources:
            requests: {{ cpu: 100m, memory: 32Mi }}
            limits: {{ memory: 256Mi }}
---
apiVersion: v1
kind: Service
metadata:
  name: {name}
spec:
  selector: {{ app: {name} }}
  ports:
    - port: 80
      targetPort: 8080
"#
    );
    fs::create_dir_all(path.join("k8s"))?;
    fs::write(path.join("k8s/deployment.yaml"), manifest)
}
