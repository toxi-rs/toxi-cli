# toxi-cli

The `toxi` command line tool. Scaffold a project, run it with live reload,
manage migrations, generate code and build for deployment.

## Install

```bash
curl -fsSL https://rust-toxi.dev/cli.sh | sh
```

The script installs the latest release. `TOXI_VERSION=4.0.0` pins a
version and `TOXI_INSTALL_DIR` picks the directory.

Or build it with Cargo:

```bash
cargo install toxi-cli
```

The package is `toxi-cli`; the binary is `toxi`.

## Quick start

```bash
toxi new my-app --type api
cd my-app
toxi dev
```

`toxi dev` builds and runs the project, then rebuilds and restarts it when
you save a file.

## Commands

| Command | What it does |
|---|---|
| `toxi new <name>` | Scaffold a project. `--type api\|fullstack\|microservice\|serverless\|bare`, `--orm diesel\|seaorm\|sqlx\|toxi-db\|none`, `--features openapi,cache-redis,...`, and `--serverless vercel` to run it as a Vercel Function |
| `toxi dev` | Build, run, watch, rebuild, restart |
| `toxi serve` | Build and run once, in release mode by default |
| `toxi build` | `cargo build`, with an option to copy the binaries out |
| `toxi generate <kind> <name>` | model, route, controller, middleware, service, validator, job, policy, event, migration, seeder |
| `toxi migrate [run\|create\|revert\|status\|make]` | Database migrations |
| `toxi make-migrations [name]` | Write a migration by comparing your models with the live schema |
| `toxi seed [run\|create]` | Seed data |
| `toxi queue [work\|list\|dlq\|clear]` | Background jobs |
| `toxi doctor` | Check the toolchain, project, config and database |
| `toxi tinker` | A REPL that compiles each snippet against your crate |
| `toxi run <file.rs>` | Run one Rust file as a script |
| `toxi profile <url>` | A quick load test |
| `toxi deploy --target aws-lambda\|docker\|vercel` | Write deployment files |
| `toxi pm2 [start\|stop\|restart\|list\|info\|monitor]` | Keep a built binary running in the background |
| `toxi version` | Print the installed version |

`toxi --help` lists them and `toxi <command> --help` lists the flags.

## Common tasks

### Day to day

```bash
toxi dev --port 8080 --env development
toxi generate model Post title:string body:text published:bool
toxi migrate run
toxi doctor
```

`toxi generate` writes under `src/`, adds the `mod` lines for you, and
never overwrites an existing file. `generate model` writes the model in
your ORM's terms (toxi-db, Diesel, SeaORM or sqlx) with the migration for
its table. Migrations and seeders go where the project's tool keeps them.

### Build a release binary

```bash
toxi build --profile dist --out-dir out
```

Scaffolded projects include a `dist` profile with fat LTO, one codegen
unit and `panic = "abort"`.

### Use your own ORM

`toxi new --type bare` gives you HTTP and nothing else: no ORM, no models,
no migrations. Add whatever data layer you like and return its errors from
a handler with `?`:

```rust,no_run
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
```

`toxi new --orm diesel|seaorm|sqlx` starts you on one of those instead, and
`toxi generate model` then writes that ORM's model and migration. Every
command works with any data layer, and a `[migrations]` table in
`toxi.toml` points `toxi migrate` and `toxi seed` at your own tool, such as
`sqlx migrate`, `diesel migration` or `cqlsh`.

### Environment

`toxi dev` and `toxi serve` pass `--host`, `--port` and `--env` to your app
as `SERVER_HOST`, `SERVER_PORT` and `TOXI_ENV`, and load `.env` first
(set `TOXI_SKIP_DOTENV` to skip it). `toxi dev` defaults `TOXI_ENV` to
`development`; `toxi serve` leaves it alone.

Database commands read `DATABASE_URL`, then `[database] url` in
`toxi.toml`.

On Linux, `toxi dev`, `serve` and `build` use `mold` or `lld` as the linker
if one is installed, and cap parallel jobs to fit your RAM.

## Docs

- [Commands](https://github.com/toxi-rs/toxi-cli/blob/main/docs/commands.md): every command and flag, with example output
- [Scaffolds](https://github.com/toxi-rs/toxi-cli/blob/main/docs/scaffolds.md): what each project type creates
- [Bring your own ORM](https://github.com/toxi-rs/toxi-cli/blob/main/docs/bring-your-own-orm.md): from `toxi new` to a
  handler running a query
- [Other databases](https://github.com/toxi-rs/toxi-cli/blob/main/docs/foreign-databases.md): `toxi migrate` and
  `toxi seed` with Cassandra, ScyllaDB, sqlx, diesel or any command line tool

[Docs](https://rust-toxi.dev/docs/toxi-cli) ·
[Repo](https://github.com/toxi-rs/toxi-cli) ·
[Changelog](https://github.com/toxi-rs/toxi-cli/blob/main/CHANGELOG.md)
