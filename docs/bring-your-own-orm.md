# Bring your own ORM

Nothing in Toxi's request path, extractors, router or error type knows what
`toxi-db` is. The CLI has a project type that reflects that: `bare` depends
on the HTTP layer and nothing else, and leaves the data layer to you.

Everything below was run end to end. The output is what the commands
printed.

## Scaffold it

```bash
toxi new widgets --type bare
```

```text
Initializing new Toxi project: widgets
Creating Bare HTTP Service...

Project created successfully!

Next steps:
  cd widgets
  toxi dev
```

`byo` is the same thing: `toxi new widgets --type byo`. Without `--type`
and with a terminal attached, it is the fifth entry in the menu, "Bare HTTP
Service (bring your own ORM and layout)".

What you get:

```text
widgets/.gitignore
widgets/Cargo.toml
widgets/DEPLOYMENT.md
widgets/README.md
widgets/src/main.rs
widgets/tests/integration_test.rs
widgets/toxi.toml
```

Seven files, one source file, an empty `tests/`. No `models/`, no
`migrations/`, no `seeds/`, no `controllers/`, no `[database]` section in
`toxi.toml`, and no `toxi migrate` in the next steps, because there is
nothing to migrate until you say otherwise.

The `Cargo.toml` it writes:

```toml
[dependencies]
# Toxi, only the features this project type needs: none. HTTP, routing and
# extractors only, so the data layer is yours.
toxi = { version = "4", default-features = false }

# Your data layer goes here. Toxi has no opinion. sqlx, diesel, sea-orm,
# rbatis, a REST client, a text file: add it and use it from a handler.
# Handlers may return AnyResult<Response>, so `?` works on its errors
# with no conversion.
#
# toxi-db is available too, if you want it:
#   toxi = { version = "4", default-features = false, features = ["database"] }

tokio = { version = "1", features = ["full"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
thiserror = "2"
```

`default-features = false` is the whole trick. The facade's default feature
set is `database`, `auth`, `templates` and `utils`; turning it off leaves
routing, extractors, the server and the error type.

## Add the ORM

```bash
cargo add sqlx --features runtime-tokio,sqlite
```

Any crate works here. The example uses sqlx because it is the one most
people reach for; diesel, sea-orm and rbatis all slot in the same way, and
so does a hand-written HTTP client against someone else's API.

## Use it from a handler

Hold the pool in router state and take it with the `State` extractor. This
file compiles:

```rust,no_run
// Toxi is the HTTP layer. sqlx is the data layer, and Toxi has never
// heard of it.

use toxi::prelude::*;
use sqlx::SqlitePool;

#[derive(Clone)]
struct Db(SqlitePool);

async fn widgets(State(db): State<Db>) -> AnyResult<Response> {
    let names: Vec<String> = sqlx::query_scalar("select name from widgets")
        .fetch_all(&db.0)
        .await?;
    Ok(Response::json_val(json!({ "widgets": names })))
}

#[tokio::main]
async fn main() -> Result<()> {
    let config = Config::load().map_err(|e| Error::InternalServerError(e.to_string()))?;
    let url = config.var_or("DATABASE_URL", "sqlite://./data.db");

    let pool = SqlitePool::connect(&url)
        .await
        .map_err(|e| Error::InternalServerError(e.to_string()))?;

    let mut app = Application::new(config);
    app.router_mut().with_state(Db(pool));
    app.router_mut().get("/widgets", widgets);
    app.run().await
}
```

```text
$ cargo check
    Checking widgets v0.1.0
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 47.91s
```

Three things are doing the work.

**`AnyResult<Response>`.** A handler returning it accepts `?` on any error
type at all, so `sqlx::Error` needs no `From` impl and no wrapper. The
generated `main.rs` shows all three handler return shapes:

```rust,no_run
# use toxi::prelude::*;
# #[derive(Debug)]
# struct AppError;
# impl std::fmt::Display for AppError {
#     fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
#         f.write_str("no widget")
#     }
# }
# impl From<AppError> for Error {
#     fn from(err: AppError) -> Self { Error::NotFound(err.to_string()) }
# }
// A handler that cannot fail returns the response.
async fn health() -> Response {
    Response::text("ok")
}

// A handler with its own error type returns it, with
// `impl From<AppError> for Error` deciding the status.
async fn widget() -> std::result::Result<Response, AppError> {
    Err(AppError)
}

// A handler talking to a library Toxi has never heard of returns
// AnyResult, and `?` works on whatever that library hands back.
async fn scratch() -> AnyResult<Response> {
    let body = std::fs::read_to_string("Cargo.toml")?;
    Ok(Response::text(body))
}
```

**`State<T>`.** `router.with_state(value)` takes anything
`Clone + Send + Sync + 'static`. A newtype around a pool is the usual
shape; a struct holding several is just as fine.

**Config, with no `[database]` section.** `config.var_or("DATABASE_URL", ...)`
reads the host environment, `.env` or an `[env]` entry, whichever has it.
Your ORM's URL does not have to live where Toxi's would.

## Which commands assume toxi-db

Most of the CLI does not care what your data layer is. These do:

| Command | What it assumes |
|---|---|
| `toxi generate model` | writes `#[derive(Model, sqlx::FromRow)]` over `toxi::db`, so the file will not compile without the `database` feature |
| `toxi migrate run\|revert\|status` | connects with `toxi_db::DbPool` and keeps a `_migrations` table, unless `[migrations]` names a command |
| `toxi make-migrations` | scans `src/models` for `#[derive(Model)]` and diffs against the live schema. This one has no other mode |
| `toxi seed run` | connects with `toxi_db::DbPool` and runs the `.sql` files in `seeds/`, unless `[seeds] run` names a command |
| `toxi doctor` | reports on `[database] url`, and connects with `toxi_db::DbPool` when toxi-db is what runs the migrations |

A `[migrations]` or `[seeds]` table in `toxi.toml` points the migration and
seed commands at whatever tool your database actually has, which is the
subject of [foreign-databases.md](foreign-databases.md).

`toxi generate migration` and `toxi generate seeder` only write timestamped
files, in the directory and with the extension those tables ask for, so
they are usable with anything that reads a file, including `sqlx migrate`,
`diesel migration` and `cqlsh`. `toxi doctor` still checks the toolchain,
the project layout, the port and the rest; the database lines warn rather
than fail when nothing is configured.

Everything else, `new`, `dev`, `serve`, `build`, `generate route`,
`generate controller`, `generate service`, `generate middleware`,
`generate validator`, `generate job`, `generate policy`, `generate event`,
`tinker`, `run`, `profile`, `deploy` and `pm2`, works the same whatever is
underneath.

## Adapting a project that was not scaffolded bare

An existing `api` or `fullstack` project is three edits away:

1. In `Cargo.toml`, drop `database` from the feature list, or replace the
   dependency with `toxi = { version = "4", default-features = false }`
   plus the features you still use.
2. Add your ORM, and delete `src/models/` if it holds generated `Model`
   derives.
3. In `toxi.toml`, the `[database]` section is only read by `toxi-db`,
   `toxi doctor` and the migration commands. Leave it for those, or delete
   it and put the URL in `[env]` or `.env` under whatever name your ORM
   wants.

Nothing else in the scaffold refers to `toxi-db`. The routes, controllers,
services, middleware, validators, jobs, policies and events the generators
write are all plain Rust over the HTTP layer.
