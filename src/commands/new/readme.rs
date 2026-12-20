//! README.md for the generated project.

use super::ProjectType;
use std::fs;
use std::path::Path;

pub(super) fn create_readme(path: &Path, name: &str, p_type: ProjectType) -> std::io::Result<()> {
    let project_kind = match p_type {
        ProjectType::Fullstack => "fullstack application",
        ProjectType::Api => "API service",
        ProjectType::Microservice => "microservice",
        ProjectType::Serverless => "serverless function",
        ProjectType::Bare => "bare HTTP service",
    };

    let structure = match p_type {
        ProjectType::Bare => r#"├── src/
│   └── main.rs        # Routes and handlers. Grow it how you like.
├── toxi.toml          # Host and port
└── tests/             # Integration tests

Nothing else is scaffolded on purpose. There is no models directory, no
migrations directory and no ORM dependency. Add sqlx, diesel, sea-orm,
rbatis, a REST client or your own code, and call it from a handler.

Handlers can return:
  Response                     when they cannot fail
  Result<Response, MyError>    with `impl From<MyError> for toxi::Error`
  AnyResult<Response>          and `?` works on any error at all"#,
        ProjectType::Serverless => r#"├── src/
│   ├── handlers/     # One file per function (api, event, cron)
│   ├── core/         # Shared domain types and business logic
│   ├── config/       # Environment-aware config loader
│   └── main.rs       # Lambda runtime in a sandbox, HTTP server locally
├── Dockerfile        # Lambda container image
├── infra/
│   └── aws/          # Terraform: API Gateway, Lambda, IAM
├── config/           # Per-environment TOML configs
├── Cargo.toml        # Minimal deps (no template, mail, storage)
├── toxi.toml      # Framework + provider config
└── .env.example"#,
        ProjectType::Microservice => r#"├── src/
│   ├── main.rs        # Config, clients, router, middleware, server
│   ├── health.rs      # /healthz and /readyz, and the drain switch
│   ├── clients.rs     # Outbound calls, with deadlines and one retry
│   ├── handlers/      # HTTP handlers (thin, delegate to core)
│   ├── core/          # Domain logic and business rules
│   ├── events/        # Event publishers / subscribers
│   ├── queues/        # Message consumer workers
│   ├── models/        # Data / domain models
│   └── config/        # Settings from the environment, and logging
├── Dockerfile         # Static binary on distroless, non-root
├── k8s/               # Deployment and Service, probes wired up
├── toxi.toml          # Framework configuration
├── migrations/        # SQL migration files
├── seeds/             # Database seed files
└── tests/             # Integration tests"#,
        _ => r#"├── src/
│   ├── main.rs        # Application entry point
│   ├── routes/        # Route registration
│   ├── controllers/   # Request handlers
│   ├── models/        # Data models and ORM structs
│   ├── services/      # Business logic
│   ├── middleware/    # Custom middleware
│   ├── validators/    # Input validation
│   ├── jobs/          # Background jobs
│   ├── policies/      # Authorization policies
│   └── events/        # Event handlers
├── toxi.toml       # Framework configuration
├── migrations/        # SQL migration files
├── seeds/             # Database seed files
└── tests/             # Integration tests"#,
    };

    let deploy_targets = match p_type {
        ProjectType::Serverless => r#"| `docker build -t <name> .`        | Lambda container image, ready for ECR |
| `toxi deploy --target aws-lambda` | Terraform and push script for the above |
| `toxi deploy --target docker`     | Plain container (Cloud Run, ECS, Fly) |
| Manual deploy                     | See `DEPLOYMENT.md` for the zip package |"#,
        ProjectType::Fullstack => r#"| Docker                    | `docker build -t <name> . && docker run -p 8080:8080 <name>` |
| AWS ECS / App Runner      | See `DEPLOYMENT.md`                                            |
| Google Cloud Run           | See `DEPLOYMENT.md`                                            |
| Fly.io                     | `fly launch`                                                    |
| Manual VPS (DigitalOcean)  | See `DEPLOYMENT.md`                                            |"#,
        ProjectType::Api => r#"| Docker                    | `docker build -t <name> . && docker run -p 8080:8080 <name>` |
| AWS ECS / App Runner      | See `DEPLOYMENT.md`                                            |
| Google Cloud Run           | See `DEPLOYMENT.md`                                            |
| Fly.io / Railway           | `fly launch` / `railway up`                                    |
| Kubernetes                 | See `DEPLOYMENT.md`                                            |"#,
        ProjectType::Bare => r#"| Docker                    | `docker build -t <name> . && docker run -p 8080:8080 <name>` |
| Anything that runs a binary | one static binary, no runtime to install                     |"#,
        ProjectType::Microservice => r#"| Docker                    | `docker build -t <name> . && docker run -p 8080:8080 <name>` |
| AWS ECS / Fargate         | See `DEPLOYMENT.md`                                            |
| Google Cloud Run           | See `DEPLOYMENT.md`                                            |
| Kubernetes                 | See `DEPLOYMENT.md`                                            |
| Fly.io                     | `fly launch`                                                    |"#,
    };

    let content = format!(
        r#"# {name}

Generated by `toxi new` as an Toxi **{project_kind}**.

## Quick Start

```bash
cargo install toxi-cli
{quick_start_cmds}
```

## Project Structure

```
{structure}
```

## Deployment

Deploy anywhere, containers, serverless, or bare metal.

| Target                  | Quick Command / Guide              |
|-------------------------|-------------------------------------|
{deploy_targets}

See **`DEPLOYMENT.md`** for step-by-step guides on every platform.

## Commands

| Command              | Description                          |
|----------------------|--------------------------------------|
| `toxi dev`        | Start dev server with hot-reload     |
| `toxi doctor`     | System health check                  |
| `toxi deploy`     | Generate deployment artifacts        |
| {migrate_cmd}
{model_cmd}"#,
        name = name,
        project_kind = project_kind,
        quick_start_cmds = match p_type {
            ProjectType::Serverless | ProjectType::Bare => "toxi dev",
            _ => "toxi migrate\ntoxi dev",
        },
        structure = structure,
        deploy_targets = deploy_targets,
        model_cmd = match p_type {
            ProjectType::Bare => "",
            _ => "| `toxi make model` | Scaffold a new model                 |\n",
        },
        migrate_cmd = match p_type {
            ProjectType::Serverless => "`toxi run script.rs` | Run a standalone Rust script      |",
            ProjectType::Bare => "`toxi run script.rs` | Run a standalone Rust script      |",
            _ => "`toxi migrate`    | Run pending migrations               |",
        },
    );

    fs::write(path.join("README.md"), content)
}
