//! toxi.toml for the generated project.

use super::ProjectType;
use std::fs;
use std::path::Path;

pub(super) fn create_config_toml(path: &Path, p_type: ProjectType) -> std::io::Result<()> {
    let mut content = String::from(
        r#"# Toxi Configuration
#
# Environment Variables, three strategies (all produce the same env::var() results):
#
# 1. [env] flat table, keys map directly to env vars:
#        [env]
#        DATABASE_URL = "postgres://..."
#        API_KEY = "secret"
#
# 2. Namespaced tables, table name becomes an UPPERCASE prefix:
#        [google]
#        client_id = "abc"        -> GOOGLE_CLIENT_ID
#        client_secret = "xyz"    -> GOOGLE_CLIENT_SECRET
#
# 3. Nested tables, flattened recursively:
#        [google.oauth]
#        client_id = "abc"        -> GOOGLE_OAUTH_CLIENT_ID
#
# .env files also work and take priority over toxi.toml values.
# Real OS environment variables always take highest priority.
#
# All strategies are interchangeable, use whichever fits best.

[server]
host = "127.0.0.1"
port = 8080
"#,
    );

    match p_type {
        ProjectType::Fullstack | ProjectType::Api => {
            content.push_str(
                r#"
[database]
url = "sqlite://./data.db"

# Define env vars here or in a .env file. Examples:
#
# [env]
# JWT_SECRET = "change-me"
#
# [platform]
# name = "my-app"              -> PLATFORM_NAME
"#,
            );
        }
        ProjectType::Bare => {
            content.push_str(
                r#"
# No [database] section: this project has no ORM wired in. If you add one,
# put its URL wherever that library expects it, or here as an env var:
#
# [env]
# DATABASE_URL = "postgres://localhost/app"
"#,
            );
        }
        ProjectType::Microservice => {
            content.push_str(
                r#"
[queue]
redis_url = "redis://localhost"

# Define env vars here or in a .env file. Examples:
#
# [env]
# JWT_SECRET = "change-me"
#
# [broker]
# url = "redis://localhost"    -> BROKER_URL
"#,
            );
        }
        ProjectType::Serverless => {
            content.push_str(
                r#"
# Serverless-specific configuration.
# Environment overrides live in config/dev.toml, config/staging.toml, config/prod.toml
# so they can be checked in safely without .env files.

[provider]
name = "aws"
region = "us-east-1"

# Each handler can be deployed as its own Lambda function.
# Define memory, timeout, and triggers per handler here.
[handlers.api]
memory = 512
timeout = 30
triggers = ["http"]

[handlers.event_processor]
memory = 1024
timeout = 60
triggers = ["sqs"]

[handlers.scheduled_task]
memory = 256
timeout = 120
triggers = ["cron"]

[env]
LOG_LEVEL = "info"
"#,
            );
        }
    }

    fs::write(path.join("toxi.toml"), content)
}
