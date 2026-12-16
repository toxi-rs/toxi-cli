//! DEPLOYMENT.md for the generated project.

use super::ProjectType;
use std::fs;
use std::path::Path;

const SERVERLESS_GUIDES: &str = include_str!("../../templates/deployment/serverless.md");
const FULLSTACK_GUIDES: &str = include_str!("../../templates/deployment/fullstack.md");
const DEFAULT_GUIDES: &str = include_str!("../../templates/deployment/default.md");

pub(super) fn create_deployment_doc(path: &Path, name: &str, p_type: ProjectType) -> std::io::Result<()> {
    let build_section = match p_type {
        ProjectType::Serverless => r#"### Build the binary

```bash
cargo build --release --target x86_64-unknown-linux-musl
```

For ARM/Graviton:
```bash
cargo build --release --target aarch64-unknown-linux-musl
```
"#,
        _ => r#"### Build the binary

```bash
cargo build --release
```"#,
    };

    let deploy_guides = match p_type {
        ProjectType::Serverless => SERVERLESS_GUIDES,
        ProjectType::Fullstack => FULLSTACK_GUIDES,
        _ => DEFAULT_GUIDES,
    };

    let content = format!(
        r#"# Deploying {name}

This guide covers deployment options for the {name} Toxi project.

{build_section}
{deploy_guides}

## Environment Variables

| Variable | Description | Default |
|----------|-------------|---------|
| `SERVER_HOST` | Bind address | `127.0.0.1` |
| `SERVER_PORT` | Port to listen on | `8080` |
| `TOXI_ENV` | Environment name | `development` |
| `DATABASE_URL` | Database connection string | — |
| `JWT_SECRET` | JWT signing secret | — |
| `REDIS_URL` | Redis connection string | — |

## Health Check

Configure your platform's health check to hit `GET /api/health` (or `/` for fullstack).
The expected success status is `200 OK`.

## Logging

By default, logs go to stdout/stderr in plain text. To enable structured JSON logging,
set `TOXI_LOG_FORMAT=json`.

## Production Checklist

- [ ] Set `TOXI_ENV=production`
- [ ] Generate a strong `JWT_SECRET`
- [ ] Use a managed database (RDS, Cloud SQL, etc.) — not SQLite in production
- [ ] Enable HTTPS via your platform's load balancer or reverse proxy
- [ ] Set up a monitoring/alerting solution
- [ ] Configure database connection pooling (max 10–20 connections per instance)
"#,
        name = name,
        build_section = build_section,
        deploy_guides = deploy_guides.replace("PROJECT_NAME", name),
    );

    fs::write(path.join("DEPLOYMENT.md"), content)
}
