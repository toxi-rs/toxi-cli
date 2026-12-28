# toxi-cli

The `toxi` command: scaffold a project, run it with reload, make and run
migrations, generate code, and build for deployment. The package is
`toxi-cli`; the binary it installs is `toxi`.

```bash
cargo install toxi-cli
```

```bash
toxi new my-app --type api
cd my-app
toxi dev
```

## Contents

- [Bring your own ORM](#bring-your-own-orm)
- [The commands](#the-commands)
- [docs/commands.md](docs/commands.md): every command and every flag, with
  real output
- [docs/scaffolds.md](docs/scaffolds.md): what each project type writes out
- [docs/foreign-databases.md](docs/foreign-databases.md): running
  `toxi migrate` and `toxi seed` against Cassandra, ScyllaDB, sqlx, diesel
  or anything else with a command line
- [docs/bring-your-own-orm.md](docs/bring-your-own-orm.md): the worked
  example, from `toxi new` to a handler running a query

## Bring your own ORM

`toxi new --type bare` scaffolds HTTP and nothing else. No ORM dependency,
no `models/`, no `migrations/` or `seeds/`, no `[database]` section, and no
`toxi migrate` in the next steps. The generated `Cargo.toml` says where to
put the data layer you actually want:

```toml
toxi = { version = "4", default-features = false }

# Your data layer goes here. Toxi has no opinion. sqlx, diesel, sea-orm,
# rbatis, a REST client, a text file: add it and use it from a handler.
```

Add the crate, hold its pool in router state, and `?` works on its errors
with no conversion, because a handler may return `AnyResult<Response>`:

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

The other four project types do depend on `toxi-db`, and `toxi generate
model` writes a struct deriving `toxi::db::Model`, so that generator is not
for you if you brought your own. Everything else in the CLI is, including
`toxi dev`, `toxi serve`, `toxi build`, `toxi doctor`, `toxi deploy` and
`toxi pm2`. `toxi migrate` and `toxi seed` too: a `[migrations]` table in
`toxi.toml` points them at your own tool, whether that is `sqlx migrate`,
`diesel migration`, `cqlsh` or a shell script.
[docs/bring-your-own-orm.md](docs/bring-your-own-orm.md) has the whole
walkthrough, and
[docs/foreign-databases.md](docs/foreign-databases.md) has the worked
ScyllaDB example.

## The commands

| | |
|---|---|
| `toxi new <name>` | scaffold a project. `--type api\|fullstack\|microservice\|serverless\|bare` |
| `toxi dev` | build, run, watch, rebuild, restart |
| `toxi serve` | build and run once, release by default |
| `toxi build` | `cargo build` with artifact copying |
| `toxi generate <kind> <name>` | model, route, controller, middleware, service, validator, job, policy, event, migration, seeder |
| `toxi migrate [run\|create\|revert\|status\|make]` | migrations |
| `toxi make-migrations [name]` | write one by diffing your models against the live schema |
| `toxi seed [run\|create]` | seeders |
| `toxi queue [work\|list\|dlq\|clear]` | background jobs |
| `toxi doctor` | check the toolchain, the project, the config and the database |
| `toxi tinker` | a REPL that compiles each snippet against your crate |
| `toxi run <file.rs>` | run one Rust file as a script |
| `toxi profile <url>` | a quick load test |
| `toxi deploy --target aws-lambda\|docker` | write deployment artifacts |
| `toxi pm2 [start\|stop\|restart\|list\|info\|monitor]` | keep a built binary running in the background |
| `toxi version` | the installed version |

`toxi --help` lists them, and `toxi <command> --help` lists the flags.

Day to day:

```bash
toxi dev --port 8080 --env development
toxi generate model Post title:string body:text published:bool
toxi migrate run
toxi doctor
```

### What each one writes to

`toxi new` writes a directory. `toxi generate` writes under `src/`, adds
the `mod` line to `src/main.rs` or `src/lib.rs` and the `pub mod` line to
the module's `mod.rs`, and refuses to overwrite a file that is already
there. `toxi generate migration` and `toxi generate seeder` write
timestamped `.sql` files to `migrations/` and `seeds/`. `toxi deploy`
writes to `deploy/`, or wherever `--output` says.

### The environment

`toxi dev` and `toxi serve` pass `--host` as `SERVER_HOST`, `--port` as
`SERVER_PORT` and `--env` as `TOXI_ENV` to the project they start.
`toxi dev` sets `TOXI_ENV=development` when you do not, so the debug error
page shows up in development and not on a server that simply never set the
variable. Both load `.env` from the project root first, unless
`TOXI_SKIP_DOTENV` is set.

Anything that touches a database reads `DATABASE_URL`, falling back to
`[database] url` in `toxi.toml`, and refuses to run rather than quietly
falling back to SQLite.

### Builds

`toxi dev`, `toxi serve` and `toxi build` tune the cargo invocation before
running it. On Linux, `mold` then `lld` is used as the linker if one is
installed, appended to any `RUSTFLAGS` you already set rather than
replacing it. Cargo's default of one codegen job per core runs a machine
out of memory on a large dependency graph, so the job count is capped at
roughly one per gigabyte of RAM, never above the core count. Neither is a
dependency and neither says anything when it does not apply.

The scaffolded `Cargo.toml` carries four profiles: `dev` with line tables
only and optimised dependencies, `release` with thin LTO, and `dist` with
fat LTO, one codegen unit and `panic = "abort"` for the binary you ship.
`toxi build --profile dist` is how you get that one.

## Versions

The CLI builds against the 4 line of toxi-core, toxi-db, toxi-config and
toxi-queue, which are the four it imports, so a project it scaffolds is a
4.x project. A generated `Cargo.toml` asks for `toxi = "4"` as a caret
requirement, so the project picks up whatever 4.x is published rather than
pinning to the version of the CLI that wrote it.

[Docs](https://rust-toxi.dev/docs/toxi-cli) ·
[Repo](https://github.com/toxi-rs/toxi-cli) ·
[Changelog](https://github.com/toxi-rs/toxi-cli/blob/main/CHANGELOG.md)
