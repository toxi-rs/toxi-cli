# What `toxi new` writes

Five project types. They differ in the directory tree, the feature list in
`Cargo.toml`, the `toxi.toml` sections, the `main.rs` and what else ships
alongside. All five get a `.gitignore`, a `README.md`, a `DEPLOYMENT.md`,
an integration test and the four build profiles (`dev`, `release`, `dist`,
and `dev.package."*"`).

Every tree below is what the command actually produced.

| `--type` | Aliases | Toxi features | ORM |
|---|---|---|---|
| `fullstack` | `web` | `full` | toxi-db |
| `api` | `minimal` | everything but templates | toxi-db |
| `microservice` | | as `api`, plus `grpc` | toxi-db |
| `serverless` | | `minimal`, `lambda` | none, add it |
| `bare` | `byo` | none | yours |

The generated manifest asks for `toxi = "4"`, a caret requirement, so a
project picks up whatever 4.x is published rather than pinning to the
version of the CLI that wrote it.

## `--type bare`

HTTP and nothing else. See [bring-your-own-orm.md](bring-your-own-orm.md)
for the walkthrough.

```text
.gitignore
Cargo.toml
DEPLOYMENT.md
README.md
src/main.rs
tests/integration_test.rs
toxi.toml
```

```toml
toxi = { version = "4", default-features = false }
thiserror = "2"
```

No `models/`, no `migrations/`, no `seeds/`, no `[database]` section, and
`toxi migrate` is not in the next steps the command prints. The `main.rs`
shows the three handler return types, `Response`,
`Result<Response, MyError>` and `AnyResult<Response>`, and the `Cargo.toml`
says where the data layer goes.

## `--type api`

A backend with no HTML. MVC-shaped directories, each with a `mod.rs` that
says which generator fills it.

```text
.gitignore
Cargo.toml
DEPLOYMENT.md
README.md
migrations/
seeds/
src/config/
src/controllers/mod.rs
src/events/mod.rs
src/jobs/mod.rs
src/main.rs
src/middleware/mod.rs
src/models/mod.rs
src/policies/mod.rs
src/routes/mod.rs
src/services/mod.rs
src/utils/
src/validators/mod.rs
tests/integration_test.rs
toxi.toml
```

```toml
toxi = { version = "4", default-features = false, features = [
    "database", "auth", "queue", "cache", "realtime", "mail",
    "storage", "graphql", "plugin", "security", "utils",
] }
```

`toxi.toml` gets `[server]` and `[database] url = "sqlite://./data.db"`,
with commented examples of the `[env]` table and a namespaced table.
`main.rs` loads the config, builds an `Application`, calls
`routes::register`, and runs. The one route is `GET /api/health`.

## `--type fullstack`

The API tree plus templates and static assets.

```text
.gitignore
Cargo.toml
DEPLOYMENT.md
README.md
migrations/
public/css/style.css
public/images/toxi.svg
public/js/app.js
seeds/
src/config/
src/controllers/mod.rs
src/events/mod.rs
src/jobs/mod.rs
src/main.rs
src/middleware/mod.rs
src/models/mod.rs
src/policies/mod.rs
src/routes/mod.rs
src/services/mod.rs
src/utils/
src/validators/mod.rs
templates/index.html
tests/integration_test.rs
toxi.toml
```

```toml
toxi = { version = "4", features = ["full"] }
```

`main.rs` registers `serve_static` on `/*` as a catch-all after the routes,
so `GET /css/style.css` serves `public/css/style.css`. `routes/mod.rs`
puts an `Arc<TemplateContext>` in router state and the index handler
renders `templates/index.html` through the `State` extractor, which is the
pattern to copy.

## `--type microservice`

Shaped for a deployment rather than for a monolith: no controllers,
services, validators or policies, which are REST monolith patterns.
Handlers for HTTP, events for async messaging, queues for consumers, core
for domain logic.

```text
.dockerignore
.gitignore
Cargo.toml
DEPLOYMENT.md
Dockerfile
README.md
k8s/deployment.yaml
migrations/
seeds/
src/clients.rs
src/config/mod.rs
src/core/mod.rs
src/events/mod.rs
src/handlers/mod.rs
src/handlers/status.rs
src/health.rs
src/main.rs
src/models/mod.rs
src/queues/mod.rs
tests/integration_test.rs
toxi.toml
```

```toml
toxi = { version = "4", default-features = false, features = [
    "database", "auth", "queue", "cache", "realtime", "mail",
    "storage", "graphql", "plugin", "security", "utils", "grpc",
] }
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter", "json"] }
prost = "0.13"
```

`grpc` is on, for the hops between services, and it is the one feature
`full` does not include.

What it scaffolds that the others do not:

- `/healthz` and `/readyz` answering different questions, in `health.rs`
- a SIGTERM handler that fails readiness before the listener closes, with
  `drain_delay` and `shutdown_timeout` read from the environment, so a
  rolling restart drains behind a load balancer that has already routed
  away
- settings from environment variables in `config/`, and JSON logs behind
  `LOG_FORMAT=json`
- request ids propagated through `RequestIdLayer` under `LoggerLayer`, so
  every access line carries one and handlers can pass it on
- `clients.rs`, with a deadline on every outbound call and a retry that
  fires on connection refused and not on a timeout
- a `Dockerfile` producing a 12 MB distroless image running as `nonroot`
- `k8s/deployment.yaml` with the probes, the grace period and the drain
  lined up

`toxi.toml` gets `[queue] redis_url` rather than a `[database]` section.

## `--serverless vercel`

Added to `--type api`, `fullstack` or `bare`, this makes the project run as
a Vercel Function, which is billed only while it answers a request:

- the `toxi` dependency gets the `serverless` feature,
- `main` hands the router to `toxi::serverless::vercel::serve` when
  `toxi::serverless::vercel::in_vercel()` is true, and starts the usual
  server otherwise,
- `vercel.json` lists the files the function reads at run time, and
  `.vercelignore` keeps `target/` and secrets out of the upload,
- `DEPLOYMENT.md` gets a Vercel section.

```text
$ toxi new site --type api --serverless vercel
```

Vercel's Rust runtime finds `Cargo.toml` and `src/main.rs` and builds the
binary. Point `DATABASE_URL` at a hosted database: the function's disk is
read-only.

## `--type serverless`

A function that runs on Lambda, and an HTTP server when it is not.

```text
.dockerignore
.env.example
.gitignore
Cargo.toml
DEPLOYMENT.md
Dockerfile
README.md
config/dev.toml
config/prod.toml
config/staging.toml
infra/aws/main.tf
infra/aws/variables.tf
src/config/mod.rs
src/core/mod.rs
src/handlers/api.rs
src/handlers/cron.rs
src/handlers/event.rs
src/handlers/mod.rs
src/main.rs
tests/integration_test.rs
toxi.toml
```

```toml
toxi = { version = "4", default-features = false, features = ["minimal", "lambda"] }
tokio = { version = "1", features = ["rt", "macros", "net", "time", "io-util"] }
tracing = "0.1"
tracing-subscriber = { version = "0.3", default-features = false, features = ["fmt", "env-filter"] }
```

`main.rs` polls the Lambda runtime API when `AWS_LAMBDA_RUNTIME_API` is
set and serves HTTP otherwise, so the same binary runs locally.
`TOXI_HANDLER` picks between the `api`, `event` and `cron` entry points, so
one image backs three functions. The generated test drives an API Gateway
payload through the router with no AWS involved.

A function sandbox runs one invocation at a time, so tokio is cut to the
five features the handlers use and the runtime is current-thread with one
accept loop. The `dist` profile goes further than the others:

```toml
[profile.dist]
inherits = "release"
lto = "fat"
codegen-units = 1
panic = "abort"
strip = "symbols"
opt-level = "s"
```

A smaller binary starts faster on a cold start. Raise `opt-level` to 3 if
a handler is compute-bound.

The `Dockerfile` builds a static musl binary into
`${LAMBDA_RUNTIME_DIR}/bootstrap` on `provided.al2023`, which is the only
path that base image runs. `config/dev.toml`, `staging.toml` and
`prod.toml` hold per-environment overrides that are safe to commit; there
is a `.env.example` but no `.env`.

`toxi.toml` gets `[provider]` and a `[handlers.*]` table per function, with
memory, timeout and triggers.

## The `.gitignore`

The same for all five:

```text
/target
Cargo.lock
*.db
*.log
.env
```

`Cargo.lock` is ignored because the scaffold is a starting point rather
than a shipped binary. Commit it once the project is one.
