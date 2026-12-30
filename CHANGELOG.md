# <div align="center"> CHANGELOG</div>

All notable changes to this project will be documented in this file.

This project adheres to [Keep a Changelog](https://keepachangelog.com/en/1.0.0/).

---

## 4.0.0 - 2026-12-30

One CLI for any data layer: `toxi new --orm`, `toxi generate model` and `toxi migrate` work with toxi-db, Diesel, SeaORM or sqlx.

### Added

- `toxi generate model` speaks the project's ORM. With Diesel it writes a `Queryable`/`Insertable` model, adds the `diesel::table!` to `src/schema.rs` and writes the `up.sql`/`down.sql` migration. With SeaORM it writes an entity under `src/entities/` and a migration registered in the `migration` crate. With sqlx it writes a `FromRow` struct with a few queries and the `.up.sql`/`.down.sql` pair. In toxi-db projects it also writes the migration that creates the table, and adds `sqlx` to `Cargo.toml` for the `FromRow` derive. A project with no data layer gets a message saying so.
- `toxi new --features openapi,cache-redis,...` turns those toxi features on in the generated `Cargo.toml`. Every facade feature is accepted, and an unknown name is refused with the list.
- `optional_` works in front of every field type in `toxi generate model`, so `optional_float` and `optional_text` work too.
- `toxi deploy --target vercel` also turns on the `serverless` feature and updates a scaffolded `main`, the same as `toxi new --serverless vercel`.
- Projects made with `--orm diesel`, `seaorm` or `sqlx` answer `GET /health`.
- `toxi migrate` delegates to diesel_cli, SeaORM's migration crate, sqlx-cli or refinery. Set `[migrations] tool`, or the CLI reads it from `Cargo.toml`. `run`, `revert`, `status` and `toxi generate migration` all go to the tool, and a missing tool is reported with its install command.
- `[migrations] new` for a custom command behind `toxi generate migration`, with `{name}` filled in.
- `toxi new --orm diesel|seaorm|sqlx|toxi-db|none`, which scaffolds a working CRUD project on that data layer with its migrations set up.
- `toxi migrate up`, `down`, `rollback`, `new` and `generate` as aliases.
- `toxi new --serverless vercel`: an `api`, `fullstack` or `bare` project that runs as a Vercel Function, with `vercel.json` and the `serverless` feature in place. `toxi deploy --target vercel` writes the same files into an existing project.
- `toxi new --type bare` (also `byo`): an HTTP-only project with no ORM, models, migrations or `[database]` section, ready for the data layer of your choice.
- `toxi new --type microservice`: health and readiness endpoints, graceful shutdown with a drain delay, env-based settings, JSON logs, request ids, outbound clients with deadlines and retries, a distroless Dockerfile and a Kubernetes deployment.
- `toxi new --type serverless`: a Lambda function that also serves plain HTTP locally, with api, event and cron entry points selected by `TOXI_HANDLER` and a Dockerfile for `provided.al2023`.
- A `[migrations]` or `[seeds]` table in `toxi.toml` points `toxi migrate`, `toxi seed` and the database check in `toxi doctor` at your own tool, with `{dir}`, `{ext}` and `{url}` substituted into the command. See [docs/foreign-databases.md](docs/foreign-databases.md).

### Fixed

- `toxi generate controller` writes handlers that compile against toxi 4: extractors in, `Response` out.
- `toxi generate` adds its `mod` lines at the top of `src/main.rs`, never inside a function body.
- `toxi deploy --target docker` copies `toxi.toml`, `templates/`, `public/`, `content/` and `migrations/` into the image when the project has them, so a fullstack app finds its pages.
- `toxi deploy` writes `Dockerfile.dockerignore` next to the Dockerfile, which is where Docker looks for it, so `target/` stays out of the build context. `deploy-aws.sh` and `docker-compose.yml` point at the `--output` directory instead of always `deploy/`.
- `toxi queue work`, `list`, `dlq` and `clear` use the queue configured in `[queue]` (Redis or Postgres). Without one, they say it is unconfigured and exit 1.
- `toxi build --out-dir <dir>` copies the built binaries and libraries into the directory on stable Rust.
- `toxi run <file.rs>` resolves the toxi crates from crates.io and prints its real version.
- `toxi new` without `--type` and without a terminal exits with a message listing the `--type` values instead of failing on the menu.
- `toxi deploy --target aws-lambda` writes a Dockerfile that uses the project's binary name and puts the bootstrap where the Lambda base image expects it.
- `toxi dev` passes `TOXI_ENV=development` to the app unless `--env` is given, since toxi 4 treats an unset environment as production. `toxi serve` sets `TOXI_ENV` only when `--env` is given, so without it the app keeps whatever the host set, and unset means production.
- `toxi deploy --target docker` binds the server to all interfaces, runs as `nonroot` on a distroless base, and gives the container a 30 second stop grace period.

### Changed

- `toxi new` generates projects that depend on `toxi = "4"` from crates.io. Existing 3.x projects are not touched; see the toxi 4.0.0 upgrade notes to move them.
- Built on the 4 series of toxi-db, toxi-config and toxi-queue.
- The minimum supported Rust version is now 1.89.
- Dropped dependencies the CLI did not use, including `hyper` and several toxi crates, so installing it compiles less.

## 3.2.1 - 2026-12-17

- `toxi dev` survives a failed build. A panic in any dev thread poisoned the mutex guarding the child process and took the watcher down with it, usually while the user was fixing a compile error.
- The four oversized files are split; the largest is now 436 lines. Generated output is byte-identical to before.

## 3.1.5 and 3.1.4 - 2026-12-16

- No entries were written at the time and the changes cannot be reconstructed from the history with confidence. The crate also went from 3.1.5 straight to 3.2.1; there was no 3.2.0.

## 3.1.3 - 2026-09-28

### Fixed
- Scaffold tests only patch crates-io with crate dirs present on
  disk, so generated projects resolve siblings from the registry in
  split-repo checkouts instead of failing on missing paths.

## 3.1.2 - 2026-09-23

### Fixed

- `dev` no longer terminates when the initial build fails. The watcher remains active without a running server, reports that it is waiting for fixes, and starts the server upon the first successful rebuild, with the consequence that compilation errors can be corrected with realtime feedback instead of requiring a manual restart.
- `dev` reports a server that exits on its own without terminating the watcher, clears the process slot so the next successful build starts a fresh process, and distinguishes a fresh start from a graceful restart in its output.
- `dev` inherits standard output in the build helper rather than piping it without draining, since an undrained pipe risks deadlock when the buffer fills and the build would stall while the watcher waits.

---

## 3.1.1 - 2026-09-23

### Fixed

- `dev` hot reload no longer loses rebuilds requested mid-build. The watcher loop polls with a timeout, so a change that lands while a build runs rebuilds right after.
- `dev` watches `src/`, `migrations/`, `seeds/`, `templates/`, `tests` plus manifest files instead of the whole project root. Watching the root pulled `target/` and `.git/` into the recursive watcher, so every build fired its own rebuild storm.
- `dev` resolves the binary name from the `[package]` section only. The old parse took the first `name =` line anywhere in the file, which picked the wrong binary in workspace roots.
- `dev` waits 5s for graceful shutdown before killing the old server. The old 2s deadline killed healthy servers mid-drain.
- The four `*_project_compiles` tests run under a mutex. They mutate the process working directory, so parallel threads stole each others cwd and failed with `NotFound`.

### Changed

- Removed 9 unused dependencies (template, cache, realtime, mail, storage, macros, utils, openapi, graphql, plugin). The CLI never imports them. This drops aws-sdk-s3 and juniper from every CLI build.
- Removed the `oxi` alias suggestion and all `oxi` references from docs. The command is `toxi`.

---

## 2.1.0 - date unknown

###  Features

- N/A

###  Bug Fixes

- Fixed  and aliased ToxiRequest and ToxiResponse types to Request and Response respectively

###  Performance Improvements

- Improved Hot reload functioning.

###  Documentation

- N/A

###  Styling

- Enhanced the full-stack template with improved styling, a better HTML structure, and the Toxi logo.

###  Tests

- N/A

###  Miscellaneous

- N/A
