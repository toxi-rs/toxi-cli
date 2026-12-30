# Bring your own ORM

Toxi works with any data layer. The `bare` project type depends on the
HTTP layer only and leaves the database to you.

## Scaffold it with your ORM

```bash
toxi new widgets --orm diesel    # or seaorm, sqlx
```

That is the bare layout below with the data layer already wired in: the
dependencies, a `main.rs` with a small CRUD API (router state, an extractor
that hands out a connection, error mapping, a transaction), a first
migration, and `[migrations] tool` in `toxi.toml` so `toxi migrate` runs
the ORM's own tool. Every project starts on SQLite and says in its
`Cargo.toml` how to move to Postgres or MySQL.

| `--orm` | You get |
|---|---|
| `diesel` | Diesel on r2d2, queries on the blocking pool, `migrations/` for diesel_cli, `src/schema.rs`, migrations applied at start |
| `seaorm` | SeaORM, an entity in `src/widget.rs`, a `migration/` crate in the workspace, migrations applied at start |
| `sqlx` | plain sqlx, reversible `migrations/` for sqlx-cli, `sqlx::migrate!` at start |
| `toxi-db` | the `api` project type, which is built on toxi-db |
| `none` | the bare layout, nothing wired in |

`--orm diesel`, `seaorm`, `sqlx` and `none` go with `--type bare` or no
`--type`. The other project types are built around toxi-db. Each one
answers `GET /health` next to the widget routes.

From there, `toxi generate model` writes models in the same ORM, with the
migration for the table:

```bash
toxi generate model Post title:string views:integer published:bool
toxi migrate run
```

Diesel gets a model in `src/models/`, a `diesel::table!` in `src/schema.rs`
and an `up.sql`/`down.sql` pair. SeaORM gets an entity in `src/entities/`
and a migration registered in `migration/src/lib.rs`. sqlx gets a
`FromRow` struct with `all`, `find` and `delete`, and a reversible
migration.

## Or start from nothing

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
| `toxi generate model` | writes a toxi-db, Diesel, SeaORM or sqlx model, whichever the project uses. With none of them it says so and writes nothing |
| `toxi migrate run\|revert\|status` | runs plain `.sql` files with its own built-in runner and keeps a `_migrations` table, unless `[migrations]` names a tool or a command, or `Cargo.toml` names a known ORM |
| `toxi make-migrations` | scans `src/models` for `#[derive(Model)]` and diffs against the live schema. This one has no other mode |
| `toxi seed run` | runs the `.sql` files in `seeds/` itself, on SQLite, Postgres or MySQL, unless `[seeds] run` names a command |
| `toxi doctor` | reports on `[database] url`, and connects with `toxi_db::DbPool` when toxi-db is what runs the migrations |

The built-in runners live in the CLI, so they work even when your app does
not depend on toxi-db. A `[migrations]` or `[seeds]` table in `toxi.toml`
points the commands at whatever tool your project actually uses; see
[Migrations](#migrations) below and
[foreign-databases.md](foreign-databases.md).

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

## Migrations

`toxi migrate` delegates to the migration tool your ORM comes with. Name it
in `toxi.toml`:

```toml
[database]
url = "postgres://localhost/app"   # handed to the tool as DATABASE_URL

[migrations]
tool = "diesel"
```

or leave `tool` out: when `Cargo.toml` depends on `diesel`, `sea-orm` or
`refinery`, that is the tool. `sqlx` counts too when toxi-db is not in the
build. `tool = "toxi-db"` keeps the built-in runner whatever `Cargo.toml`
says.

### Diesel

```toml
[migrations]
tool = "diesel"
dir = "migrations"   # the default
```

| toxi | runs |
|---|---|
| `toxi migrate run` | `diesel migration run --migration-dir migrations` |
| `toxi migrate revert` | `diesel migration revert --migration-dir migrations` |
| `toxi migrate status` | `diesel migration list --migration-dir migrations` |
| `toxi generate migration add_users` | `diesel migration generate --migration-dir migrations add_users` |

Install diesel_cli with the backends you use:

```bash
cargo install diesel_cli --no-default-features --features postgres,sqlite
```

### SeaORM

```toml
[migrations]
tool = "sea-orm"
dir = "migration"   # the default: SeaORM keeps migrations in a crate
```

Each verb runs the migration crate's own binary from inside `migration/`,
the same thing `sea-orm-cli migrate` does, so nothing extra has to be
installed: `up`, `down`, `status` and `generate <name>`. Make the crate
with `sea-orm-cli migrate init` if you do not have one yet;
`toxi new --orm seaorm` writes it for you.

### sqlx

```toml
[migrations]
tool = "sqlx"
```

| toxi | runs |
|---|---|
| `toxi migrate run` | `sqlx migrate run --source migrations` |
| `toxi migrate revert` | `sqlx migrate revert --source migrations` |
| `toxi migrate status` | `sqlx migrate info --source migrations` |
| `toxi generate migration add_users` | `sqlx migrate add -r --source migrations add_users` |

```bash
cargo install sqlx-cli --no-default-features --features rustls,postgres,sqlite
```

### refinery

```toml
[migrations]
tool = "refinery"
```

`toxi migrate run` runs `refinery migrate -e DATABASE_URL -p migrations`.
`toxi generate migration add_users` writes the next `V{n}__add_users.sql`.
refinery has no down migrations and no status command, so `revert` and
`status` say so and stop.

### Anything else

Name the commands yourself. Each one is a shell line or an argv list, with
`{dir}`, `{url}` and, for `new`, `{name}` filled in:

```toml
[migrations]
runner = "command"
run = "./bin/migrate up"
revert = "./bin/migrate down"
status = "./bin/migrate status"
new = ["./bin/migrate", "create", "{name}"]
```

A command set next to `tool` replaces that one verb and keeps the rest.

### When the tool is missing

The CLI checks before it starts anything:

```text
$ toxi migrate run
error: `diesel` was not found on PATH, and `diesel migration run --migration-dir migrations` needs it.
This project's migrations run with diesel (set in toxi.toml). Install it with:
  cargo install diesel_cli --no-default-features --features postgres,sqlite
  (pick the backends you use; mysql is the third)
```

`toxi doctor` shows the same thing ahead of time, one line per verb.

## Adapting a project that was not scaffolded bare

An existing `api` or `fullstack` project is three edits away:

1. In `Cargo.toml`, drop `database` from the feature list, or replace the
   dependency with `toxi = { version = "4", default-features = false }`
   plus the features you still use.
2. Add your ORM, and delete `src/models/` if it holds generated `Model`
   derives.
3. In `toxi.toml`, the `[database]` section is read by `toxi-db`,
   `toxi doctor` and the migration commands, which pass it on as
   `DATABASE_URL`. Keep it, and set `[migrations] tool` to your ORM's.

Nothing else in the scaffold refers to `toxi-db`. The routes, controllers,
services, middleware, validators, jobs, policies and events the generators
write are all plain Rust over the HTTP layer.
