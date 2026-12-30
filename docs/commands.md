# Every command

Install the CLI with `curl -fsSL https://rust-toxi.dev/cli.sh | sh` (`TOXI_VERSION` pins a
version, `TOXI_INSTALL_DIR` picks the directory) or `cargo install toxi-cli`.

```text
$ toxi --help
Toxi Framework CLI

Usage: toxi <COMMAND>

Commands:
  serve            Start the current project in release mode
  new              Create a new Toxi project
  generate         Generate code
  migrate          Database migrations
  make-migrations  Generate a declarative migration by diffing models with current schema
  seed             Database seeders
  queue            Queue management
  doctor           System health check
  build            Production build
  dev              Start development server with hot reload
  version          Print the installed CLI version
  tinker           Open an interactive console (REPL) for your project
  profile          Benchmark/profile an HTTP target URL
  run              Run a single Rust file as a script (standalone or within a project)
  deploy           Generate deployment artifacts for serverless/container targets
  pm2              Process management (PM2-style)
  help             Print this message or the help of the given subcommand(s)

Options:
  -h, --help     Print help
  -V, --version  Print version
```

There are hidden aliases for the forms the published docs used:
`toxi make` for `toxi generate`, `toxi migrate:rollback`, `toxi db:seed`,
`toxi queue:work`, `toxi queue:list`, `toxi queue:dlq` and
`toxi queue:clear`. They do the same thing and do not show in `--help`.

## `toxi new`

```text
Usage: toxi new [OPTIONS] <NAME>

Arguments:
  <NAME>  Project name

Options:
  -t, --project-type <PROJECT_TYPE>  Project type: api, fullstack, microservice, serverless, bare [alias: --type]
      --template <TEMPLATE>          The same thing under another name. Aliases: web = fullstack, minimal = api, byo = bare
      --features <FEATURES>          Comma-separated toxi features to turn on, such as openapi,cache-redis
      --serverless <PLATFORM>        Make the project ready to run as a function on this platform: vercel. Works with --type api, fullstack or bare
      --orm <ORM>                    Data layer to wire in: diesel, seaorm, sqlx, toxi-db or none. diesel, seaorm, sqlx and none use the bare layout
  -h, --help                         Print help
```

`--serverless vercel` turns on the `serverless` feature, makes `main` hand the
router to `toxi::serverless::vercel::serve` when it runs on Vercel, and
writes `vercel.json` and `.vercelignore`. Off Vercel the project starts as
a normal server. See [scaffolds.md](scaffolds.md#--serverless-vercel).

`--orm diesel`, `seaorm` or `sqlx` writes the bare layout with that data
layer wired in and `[migrations] tool` set, so `toxi migrate` runs the
ORM's own tool. `--orm toxi-db` is the `api` type. See
[bring-your-own-orm.md](bring-your-own-orm.md).

`--type` and `--template` take the same values and the first one given
wins. `web` means `fullstack`, `minimal` means `api`, `byo` means `bare`,
and the value is matched case insensitively.

`--features` adds toxi features to the generated `Cargo.toml`, on top of
the ones the project type already has. It takes the facade's feature
names, such as `openapi`, `cache-redis`, `queue-postgres`, `queue-redis`,
`security-sanitize`, `auth-oauth2` or `ws`, and refuses anything else with
the full list:

```text
$ toxi new my-app --type api --features openapi,cache-redis
toxi features turned on: openapi, cache-redis
```

With no type and a terminal attached, it asks:

```text
Select project type
> Fullstack Application (Frontend + Backend)
  REST API (Backend only)
  Microservice (Minimal, specialized)
  Serverless Function (Event-driven)
  Bare HTTP Service (bring your own ORM and layout)
```

With no type and no terminal, which is CI, a Dockerfile and anything piped,
it says what to do instead of failing on a menu nobody can answer:

```text
$ toxi new nope < /dev/null
Initializing new Toxi project: nope
✗ No project type given and stdin is not a terminal, so there is nobody to ask.
Pass --type with one of: fullstack, api, microservice, serverless, bare
  (aliases: web = fullstack, minimal = api, byo = bare)

  toxi new my-app --type api
```

A value that is not one of them lists the same set:

```text
$ toxi new nope --type rails
Initializing new Toxi project: nope
✗ Invalid project type/template `rails`. Options: fullstack, web, api, minimal, microservice, serverless, bare, byo
```

`toxi new` creates the directory and fails if it already exists. See
[scaffolds.md](scaffolds.md) for what each type writes.

## `toxi dev`

```text
Usage: toxi dev [OPTIONS]

Options:
  -a, --addr <ADDR>      Address to bind to (host:port)
      --host <HOST>      Host passed to the project as SERVER_HOST
      --port <PORT>      Port passed to the project as SERVER_PORT
      --env <ENV>        Environment passed to the project as TOXI_ENV. Defaults to development
      --bin <BIN>        Run a specific binary target instead of the default
      --watch <WATCH>    Paths to watch, replacing the default set. Repeatable
      --ignore <IGNORE>  Extra substrings to ignore, on top of target, node_modules and .git
      --hot-reload       Hot reload, which is already the default
      --no-hot-reload    Build and run once, with no watcher
  -h, --help             Print help
```

Finds the project root by walking up for `toxi.toml` or `Cargo.toml`, loads
`.env` from there unless `TOXI_SKIP_DOTENV` is set, builds the binary, and
starts it. Then it watches, rebuilds on a change, and restarts.

`--addr` is split on the last colon into a host and a port. `--host` and
`--port` win over it where both are given. A malformed address is refused
before anything is built:

```text
invalid address `not-an-addr`; expected host:port
```

The binary name comes from `--bin`, or from the `[package] name` in
`Cargo.toml`, and only that section: a workspace manifest has other `name`
keys that would resolve to the wrong binary.

**What is watched.** `src/`, `migrations/`, `seeds/`, `templates/` and
`tests/`, plus `Cargo.toml`, `Cargo.lock`, `toxi.toml` and `.env`, and only
those that exist. Watching the project root instead would pull in `target/`
and `.git/`, and every build would fire its own rebuild. `--watch` replaces
that set.

A change counts when it is a create, a remove or a data modification, the
path is not inside `target/`, `node_modules/` or `.git/` or matching an
`--ignore` substring, and the file is one of `Cargo.toml`, `Cargo.lock`,
`toxi.toml`, `.env`, or has one of these extensions: `rs`, `toml`, `html`,
`css`, `js`, `sql`, `md`, `yaml`, `yml`, `json`, `env`.

**A failed build does not end the watcher.** Nothing in the loop does: a
build that does not compile, a cargo that is not on `PATH`, a binary that
will not start. Those are all things you are about to fix in an editor, and
the watcher has to be alive to notice when you do. The server starts on the
first build that succeeds. A change landing mid-build is not lost: the loop
polls with a timeout and rebuilds straight after.

**Restarts are graceful.** `SIGTERM` first, then up to five seconds for the
process to drain, then `SIGKILL`. On Windows there are no signals and the
child is killed.

Build output is streamed as it happens.

`--no-hot-reload` skips all of it and runs the project once, in debug.

## `toxi serve`

```text
Usage: toxi serve [OPTIONS]

Options:
  -a, --addr <ADDR>  Address to bind to
      --host <HOST>  Host override passed to the project as SERVER_HOST
      --port <PORT>  Port override passed to the project as SERVER_PORT
      --env <ENV>    Environment override passed to the project as TOXI_ENV
      --bin <BIN>    Run a specific binary target instead of the default
      --debug        Run in debug mode (default is release)
      --skip-build   Skip cargo build; run existing binary (use with caution)
  -h, --help         Print help
```

`cargo run --release`, with the overrides applied to the child's
environment, and no watcher. `--debug` drops the `--release`.

`--skip-build` runs `target/release/<bin>` (or `target/debug/<bin>` with
`--debug`) directly, and exits if it is not there:

```text
✗ Binary not found, build first or remove --skip-build
```

Unlike `dev`, `serve` does not default `TOXI_ENV`: it passes the value only
when `--env` says so, so a deployment keeps whatever the host set. Nothing
said is production.

## `toxi build`

```text
Usage: toxi build [OPTIONS]

Options:
  -r, --release                        Build with the release profile
      --profile <PROFILE>              Build with a named profile, such as dist. Overrides --release
      --target <TARGET>                Target triple to cross compile for
      --features <FEATURES>            Comma separated features to enable
      --all-features                   Build all features
      --no-default-features            Disable default features
      --out-dir <OUT_DIR>              Copy final artifacts to this directory
      --frozen                         Require Cargo.lock is up to date
      --locked                         Require Cargo.lock is present
      --manifest-path <MANIFEST_PATH>  Path to Cargo.toml
  -v, --verbose                        Pass -v to cargo
  -h, --help                           Print help
```

A `cargo build` with the flags passed through, and the linker and job count
tuning described in the README. `--profile` and `--release` are the same
switch: a named profile wins and `--release` is not also passed.

`--out-dir` collects the build into a directory, creating it if it is not
there:

```text
$ toxi build --out-dir out
Building Toxi project
ℹ Copied 1 artifact(s) to out

Build succeeded:
  Compilation completed successfully
$ ls out
app
```

Compiler diagnostics print as usual.

What is collected is the binaries, and any `cdylib` or `staticlib`, of the
packages in your tree. A dependency out of the registry or a git checkout
that happens to build a loadable library is left where it is.

The scaffolded manifests carry a `dist` profile with fat LTO, one codegen
unit and `panic = "abort"`, which is the one to ship:

```bash
toxi build --profile dist
```

## `toxi generate`

```text
Usage: toxi generate <COMMAND>

Commands:
  model       Generate a model
  route       Generate a route module
  controller  Generate a controller
  middleware  Generate middleware
  service     Generate a service
  validator   Generate a validator
  job         Generate a background job
  policy      Generate an authorization policy
  event       Generate a domain event
  migration   Generate a migration file
  seeder      Generate a seeder file
  help        Print this message or the help of the given subcommand(s)

Options:
  -h, --help  Print help
```

`toxi make` is the hidden alias for the same tree.

Every generator writes one file under `src/<kind>s/`, adds `mod <kind>s;`
to `src/main.rs` or `pub mod <kind>s;` to `src/lib.rs` if it is not already
there, adds the `pub mod <file>;` line to that directory's `mod.rs`, and
**refuses to overwrite a file that already exists**. The name is converted
to snake case for the filename and kept as written for the type.

A name must start with a letter or underscore and hold only letters, digits
and underscores. Route names also accept hyphens, and need not start with
a letter.

`toxi generate model` writes the model for whichever data layer the
project uses, and the migration that creates its table:

| Data layer | Model | Migration |
|---|---|---|
| toxi-db (`api`, `fullstack`, `microservice`) | `src/models/<name>.rs` with `#[derive(Model, sqlx::FromRow)]`, and `sqlx` added to `Cargo.toml` | `migrations/<timestamp>_create_<table>.sql` |
| Diesel (`--orm diesel`) | `src/models/<name>.rs` with `Queryable`, `Selectable` and an `Insertable` `New<Name>`, and a `diesel::table!` added to `src/schema.rs` | `migrations/<timestamp>_create_<table>/up.sql` and `down.sql` |
| SeaORM (`--orm seaorm`) | `src/entities/<name>.rs` with `DeriveEntityModel` | `migration/src/m<timestamp>_create_<table>.rs`, registered in `migration/src/lib.rs` |
| sqlx (`--orm sqlx`) | `src/models/<name>.rs` with `sqlx::FromRow` and `all`, `find` and `delete` queries | `migrations/<timestamp>_create_<table>.up.sql` and `.down.sql` |

The data layer is the `[migrations] tool` in `toxi.toml`, or the ORM named
in `Cargo.toml`. Diesel, SeaORM and sqlx want the columns spelled out, so
the model and the migration agree. A project with none of these, such as
`--type bare` or `--type serverless`, gets a message saying so instead of a
file that does not compile. The SQL is SQLite's; on Postgres the key
column is `BIGSERIAL PRIMARY KEY`.

```text
$ toxi generate model Post title:string body:text published:bool
✅ Added sqlx to Cargo.toml, for #[derive(sqlx::FromRow)]
✅ Model created: src/models/post.rs
✅ Migration created: migrations/20261230120000_create_posts.sql
```

```rust,no_run
use serde::{Deserialize, Serialize};
use toxi::db::Model;

// Generated by `toxi generate model`.
// Edit this struct to match the schema you want to persist.
// If you rename fields here, keep the migration SQL in sync.
#[derive(Debug, Clone, Serialize, Deserialize, Model, sqlx::FromRow)]
#[model(table = "posts")]
pub struct Post {
    // Keep this aligned with your database primary key type.
    pub id: i64,
    pub title: String,
    pub body: String,
    pub published: bool,
}
```

Field arguments are `name:type` pairs. The table name is the snake cased
struct name, pluralised. With no fields, a toxi-db model gets `id` and a
commented example.

The type vocabulary is fixed, matched case insensitively, and anything
outside it is refused with `unsupported field type`:

| Written | Rust |
|---|---|
| `string`, `text`, `uuid`, `json` | `String` |
| `integer`, `int`, `bigint`, `timestamp`, `datetime` | `i64` |
| `float`, `double`, `decimal` | `f64` |
| `boolean`, `bool` | `bool` |
| `optional_<any of the above>` | `Option<...>` |

JSON is stored as text, which every SQLite driver reads with no extra
features.

```text
$ toxi generate route Post
✅ Route created: src/routes/post.rs
```

A route module gets `register(router: &mut Router)` with the five REST
handlers wired to `/posts` and `/posts/:id`, and the registration is added
to `src/routes/mod.rs`. The path segment is pluralised unless the name
already ends in `s`.

`migration` and `seeder` are the same as `toxi migrate create` and
`toxi seed create`. Both write a plain timestamped file any tool can read,
in the directory and with the extension `[migrations]` and `[seeds]` ask
for:

```text
$ toxi generate migration create_posts
✅ Created migration: migrations/20261222125151_create_posts.sql

Edit the migration file to add SQL:
  - Add your UP migration after '-- migrate:up'
  - Add your DOWN migration after '-- migrate:down'

$ toxi generate seeder posts
✅ Created seeder: seeds/20261222125151_posts.sql

Edit the file to add your seed data.
```

## `toxi migrate`

```text
Usage: toxi migrate [COMMAND]

Commands:
  create  Create a new migration, with the project's tool when it has one [aliases: new, generate]
  run     Run pending migrations [alias: up]
  revert  Revert the last migration [aliases: rollback, down]
  status  Show migration status
  make    Generate a declarative migration
  help    Print this message or the help of the given subcommand(s)

Options:
  -h, --help  Print help
```

With no subcommand it runs `run`.

`run`, `revert`, `status` and `create` go to the project's migration tool
when it has one: `[migrations] tool = "diesel"`, `"sea-orm"`, `"sqlx"` or
`"refinery"` in `toxi.toml`, or the same found in `Cargo.toml`. See
[bring-your-own-orm.md](bring-your-own-orm.md#migrations). A `[migrations]`
table can also name any command, `cqlsh` or a shell script; see
[foreign-databases.md](foreign-databases.md). Everything below is the
built-in runner, which needs no toxi-db in your app.

The database URL comes from `DATABASE_URL`, falling back to
`[database] url` in `toxi.toml`. Neither set is an error, not a silent
fallback to SQLite:

```text
DATABASE_URL not set. Configure it in toxi.toml [database.url] or set it in
your .env file.
```

A migration file holds `-- migrate:up` and `-- migrate:down` sections.
Applied versions are tracked in a `_migrations` table.

```text
$ toxi migrate run
Running 1 pending migrations...

⏫ Applying: 20261222125151_create_posts - create_posts
   ✅ Done

✅ All migrations run successfully!

$ toxi migrate status
Migrations:

  ✅ Applied 20261222125151_create_posts - create_posts

Total: 1 migrations (1 applied, 0 pending)

$ toxi migrate revert
⏬ Reverting: 20261222125151_create_posts - create_posts
   ✅ Done

✅ Migration reverted successfully!
```

`run` with nothing pending says `✅ No pending migrations.` and stops. A
migration whose up section is empty is reported and skipped. `revert`
reverts one, the last applied, and says so when there is no down section.

`toxi migrate:rollback` is the hidden alias for `revert`.

`[migrations] dir` moves the directory, and `[migrations] extension` and
`[migrations] template` decide what `toxi migrate create` writes into it.

## `toxi make-migrations`

```text
Usage: toxi make-migrations [OPTIONS] [NAME]

Arguments:
  [NAME]  Name of the migration

Options:
      --dry-run  Dry run: show SQL without writing files
  -h, --help     Print help
```

Also spelled `toxi migrate make`. It writes a migration by diffing your
models against the live schema, rather than by hand.

It parses every `.rs` file under `src/models`, falling back to `src/`, with
`syn`, and takes the structs carrying `#[derive(..., Model, ...)]`. The
table name comes from `#[model(table = "...")]`. Then it connects to the
database, inspects each table, and writes the difference:

- a table the database does not have becomes a `CREATE TABLE`
- a column the model has and the table does not becomes an
  `ALTER TABLE ... ADD COLUMN`, with the down side dropping it
- a column the table has and the model does not becomes an
  `ALTER TABLE ... DROP COLUMN`, and the down side is a `-- TODO` comment,
  because reconstructing a dropped column needs history nobody kept

```text
🔍 Scanning models and detecting schema drift...
  ➕ Detected new column: posts.published
```

It reads the schema through toxi-db, so a project whose migrations are run
by a declared command has no use for it and is told so rather than being
connected to the wrong thing:

```text
$ toxi make-migrations
✗ `toxi make-migrations` reads the schema through toxi-db, and this project's
  migrations are run by a command named in toxi.toml. Write the migration into
  db/migrations yourself, then `toxi migrate run`.
```

With no models it stops:

```text
No models found with #[derive(Model)]. Ensure your models are in src/models/
and use the derive macro.
```

`--dry-run` prints the SQL and writes nothing. Read it before you run it:
a generated `DROP COLUMN` is still a `DROP COLUMN`.

## `toxi seed`

```text
Usage: toxi seed [COMMAND]

Commands:
  run     Run database seeders
  create  Create a new seeder
  help    Print this message or the help of the given subcommand(s)

Options:
  -h, --help  Print help
```

With no subcommand it runs `run`. `toxi db:seed` is the hidden alias.

`run` reads every `.sql` file in `seeds/`, sorted by filename, which is
sorted by timestamp, and executes each statement. No seeds directory and no
seed files are both fine and say so. `[seeds] dir` and `[seeds] extension`
move and rename them, and `[seeds] run` hands the whole job to a command of
your own instead.

```text
$ toxi seed run
Running 1 seeders...

🌱 Seeding: 20261222125151_posts.sql
   ✅ Done

✅ All seeders run successfully!
```

Statements are split on semicolons with `--` comment lines dropped. The
generated seeder inserts into `users` as an example; replace it with what
your schema actually has.

## `toxi queue`

```text
Usage: toxi queue <COMMAND>

Commands:
  work   Start queue worker
  list   List queue statistics
  dlq    List dead letter queue
  clear  Clear all pending jobs
  help   Print this message or the help of the given subcommand(s)

Options:
  -h, --help  Print help
```

`work` takes `-w, --workers <N>`, default 4. The hidden aliases are
`toxi queue:work`, `queue:list`, `queue:dlq` and `queue:clear`.

All four open the queue the application uses, built from `[queue]` in
`toxi.toml`: `driver = "redis"` with a `redis_url`, or
`driver = "postgres"` against `[database] url`. The queue is named `jobs`.

```text
$ toxi queue list
📊 Queue Statistics

┌─────────────────────────────────────┐
│ In the queue                        │
├─────────────────────────────────────┤
│ Pending:                          4 │
│ Running:                          1 │
│ Dead Letter:                      1 │
└─────────────────────────────────────┘
```

The three figures are counted in Redis or Postgres, so they cover every
worker on the queue rather than this one command. The lifetime counters on
`QueueStats` are not shown: they count what one process did, and this
process has just started.

`driver = "memory"`, or no `[queue]` section at all, is reported as
unconfigured and the command exits 1. A memory queue lives inside one
process, so there would be nothing for another process to read:

```text
$ toxi queue list
✗ No shared queue is configured: [queue] driver is "memory". A memory queue
  lives inside one process, so this command would have nothing to read. Set
  [queue] driver to "redis" or "postgres" in toxi.toml.
$ echo $?
1
```

`work` runs workers against that same configured queue. It dispatches
through a registry it has no way to populate, so a job type defined in your
application is not something this command can run: it is a way to drain or
watch a queue, and the worker you ship is the one you start from your own
binary.

`clear` empties the queue and leaves the dead letter queue alone, which is
what `Queue::clear` does on every backend. It asks first and takes `y`:

```text
⚠️  Are you sure you want to clear all pending jobs? (y/N):
```

## `toxi doctor`

Reads the configuration the way the application does, through
`Config::load`, and then checks the things that actually stop a project
running.

```text
$ toxi doctor

toxi doctor

  ok rustc               rustc 1.100.1 (20ddd0171 2026-11-25)
  ok cargo               cargo 1.100.1 (3acc79c0c 2026-11-05)
  ok linker              mold, builds will use it
  ok project             /home/you/blog
  ok toxi.toml           present
  ok runner              toxi-db, built in
  ok migrations          1 .sql file(s)
  ok seeds               1 .sql file(s)
  ok environment         production (production)
  ok listen              127.0.0.1:8080
  warn port                127.0.0.1:8080 is not bindable (Address already in use (os error 98))
                              something else is using it, or the host is not an address on this machine
  ok database            sqlite://./data.db
  warn jwt secret          not set
                              sign-in tokens cannot be issued until JWT_SECRET is set
  ok database reachable  connected
  warn migrations          no migration table
                              run: toxi migrate run

3 warning(s)
```

Each line is ok, a warning, or a problem, and anything but ok comes with
what to do about it.

| Check | |
|---|---|
| rustc, cargo | on `PATH`, and their versions. No cargo is a problem |
| linker | whether `mold` or `lld` was found |
| project | the root it walked up to |
| toxi.toml | present, or a warning that settings fall back to defaults, and any `[migrations]` or `[seeds]` key it does not recognise |
| runner | toxi-db, or the commands `[migrations]` names, one row each, with the first word checked against `PATH` |
| migrations, seeds | how many files of the configured extension, when the directory exists |
| environment | the name and what it resolves to |
| listen | host and port from the config |
| port | whether that address binds right now |
| database | the url, with the password redacted |
| jwt secret | missing, still `change-me`, or shorter than 32 characters. A placeholder in production is a problem, not a warning |
| debug | a problem when `app.debug` is on in production |
| database reachable | connects, with a five second timeout. Skipped when a command runs the migrations, since the url is that tool's business and toxi-db only speaks Postgres, MySQL and SQLite |
| migrations | whether `_migrations` is there |

Against a project that runs its migrations through a command it reports on
that instead:

```text
  ok runner          commands named in toxi.toml
  ok migrate run     ./scripts/cql-migrate.sh run
  ok migrate revert  ./scripts/cql-migrate.sh revert
  ok migrate status  ./scripts/cql-migrate.sh status
  ok seed run        ./scripts/cql-seed.sh
  ok migrations      1 .cql file(s)
  ok seeds           1 .cql file(s)
  ...
  ok database        no url; the configured runner carries its own connection details
```

It does not check whether environment variables are set. An application
reads its settings through `Config::load`, which takes them from
`toxi.toml` and `.env` as readily as from the environment, and a variable
being set says nothing about whether the thing behind it works.

## `toxi tinker`

An interactive console. Each snippet you type is written into
`src/bin/_tinker.rs`, compiled and run, with your crate imported if the
project has a `src/lib.rs`. `.env` is loaded first. Ctrl-D or `exit` ends
the session and removes the temporary file.

It is a compile per snippet, so it is slower than a REPL over an
interpreter and it sees exactly what your code sees.

## `toxi run`

```text
Usage: toxi run [OPTIONS] <FILE>

Arguments:
  <FILE>  Path to the Rust file to execute

Options:
      --deps <DEPS>  Extra dependencies to include (crate names, comma-separated)
  -h, --help         Print help
```

Runs one Rust file.

**Inside a cargo project**, the file is placed under `src/bin/` and run
with `cargo run --bin`, so it is built against your project's dependencies
and, if there is a `src/lib.rs`, your crate.

**Outside one**, a temporary project is built in `~/.cache/toxi-run/`, in a
directory keyed by a hash of the dependency list, so a second run with the
same dependencies reuses the build. That project depends on `toxi` and
every `toxi-*` crate at `"4"`, from crates.io, plus `tokio`,
`serde` and `serde_json`, so a script can `use toxi::...` with nothing to
declare.

```text
$ toxi run hello.rs
Toxi Runner v4.0.0
ℹ Running in standalone mode
ℹ Running hello.rs (standalone)
hello from a toxi script
✓ Completed successfully
```

`--deps` adds crates: `--deps chrono` takes the newest, `--deps serde@1.0`
pins. The dependency set is part of the cache key, so changing it builds a
fresh project rather than re-resolving the old one.

## `toxi profile`

```text
Usage: toxi profile [OPTIONS] <URL>

Arguments:
  <URL>  Target URL to load test

Options:
  -c, --concurrency <CONCURRENCY>  Concurrency level (number of parallel workers) [default: 10]
  -r, --requests <REQUESTS>        Total number of requests to perform [default: 100]
  -h, --help                       Print help
```

Sends `--requests` GETs across `--concurrency` workers and reports
throughput and latency. The total is divided between the workers by integer
division, so a request count that is not a multiple of the concurrency
sends slightly fewer than you asked for.

It is a quick sanity check, with no warmup and no keep-alive tuning.

## `toxi deploy`

```text
Usage: toxi deploy [OPTIONS]

Options:
  -t, --target <TARGET>  Target platform: aws-lambda, docker or vercel [default: aws-lambda]
  -o, --output <OUTPUT>  Output directory for artifacts [default: deploy]
  -h, --help             Print help
```

Writes deployment artifacts. Three targets, and anything else is refused:

```text
$ toxi deploy --target cloudflare
✗ Unknown deploy target: cloudflare. Options: aws-lambda, docker, vercel
```

`--target vercel` writes `vercel.json` and `.vercelignore` into the project
root, since that is where Vercel looks, and ignores `--output`. It lists
`toxi.toml` and whichever of `templates/`, `content/` and `migrations/`
exist as files the function needs. It also makes the two edits
`toxi new --serverless vercel` makes: the `serverless` feature on the `toxi`
dependency, and `main` handing the router to
`toxi::serverless::vercel::serve` when it runs on Vercel. A `main` that no
longer looks like the scaffold's is left alone, with a note saying what to
change.

The binary name is read out of `[package] name` in `Cargo.toml`, so the
generated files name the real binary.

```text
$ toxi deploy --target aws-lambda --output lam
» Generating AWS Lambda deployment artifacts
ℹ   Wrote lam/Dockerfile
ℹ   Wrote lam/deploy-aws.sh
ℹ   Wrote lam/lambda.tf
✓ AWS Lambda artifacts generated. See lam/ for the Dockerfile and scripts.
```

```text
lam/Dockerfile
lam/Dockerfile.dockerignore
lam/deploy-aws.sh
lam/lambda.tf
```

`Dockerfile.dockerignore` keeps `target/` and the local database out of the
build context. Older Docker builders only read `.dockerignore` at the
project root, so the same list is written there too when the project has
none.

The Dockerfile builds a static musl binary and puts it at
`${LAMBDA_RUNTIME_DIR}/bootstrap`, which is the only thing the
`provided.al2023` base image will exec. `deploy-aws.sh` runs the image
against AWS's runtime interface emulator before it touches ECR.

```text
$ toxi deploy --target docker --output deploy
» Generating Docker deployment artifacts
ℹ   Wrote deploy/Dockerfile
ℹ   Wrote deploy/docker-compose.yml
✓ Docker artifacts generated. See deploy/ for the Dockerfile.
```

```text
deploy/Dockerfile
deploy/Dockerfile.dockerignore
deploy/docker-compose.yml
```

The image is distroless and runs as `nonroot` from `/app`, with whichever of
`toxi.toml`, `templates/`, `public/`, `content/` and `migrations/` the
project has copied in beside the binary. It sets `SERVER_HOST` so the
server binds an address the published port can reach, rather than loopback
inside the container, and the compose file gives the container a 30 second
stop grace period so a rolling restart can drain.

## `toxi pm2`

```text
Usage: toxi pm2 <COMMAND>

Commands:
  start    Start a process in the background
  stop     Stop a running process
  restart  Restart a process
  list     List all running processes
  info     Show detailed info about a process
  monitor  Monitor processes in real-time
  help     Print this message or the help of the given subcommand(s)

Options:
  -h, --help  Print help
```

Keeps a built binary running in the background. State lives in
`.toxi_procs.json` in the working directory, so it is per project and does
not survive being run from somewhere else.

```text
$ toxi pm2 list

Toxi Process List
ℹ No processes running
ℹ Start a process with: toxi pm2 start
```

`start` takes an optional name and `--release`. `stop`, `restart` and
`info` take a name or an id. `monitor` refreshes the list until you
interrupt it.

It is a process table and a signal sender. There is no log capture, no
restart on crash and no resource limiting: for anything that has to stay up
unattended, use systemd, a container runtime or a real supervisor.

## `toxi version`

```text
$ toxi version
toxi 4.0.0
```

`toxi --version` prints the same thing.

## Errors

A command that fails exits non-zero and prints one line, categorised by
what the message looks like: a build or missing-file message is printed as
a compile error, one mentioning a connection, a database or a timeout as a
runtime error, one mentioning permission as a permission error, and
anything else plainly.

## Releases

`.github/workflows/release.yml` builds the binary for seven targets on a
`v*` tag or a manual dispatch, and attaches the archives and their
checksums to a GitHub release. Every crate resolves from crates.io and the
build runs with `--locked`.
