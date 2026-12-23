# <div align="center"> CHANGELOG</div>

All notable changes to this project will be documented in this file.

This project adheres to [Keep a Changelog](https://keepachangelog.com/en/1.0.0/).

---

## 4.0.0 - 2026-12-18

### Fixed

- `toxi migrate run`, `revert` and `status`, `toxi seed run` and the database half of `toxi doctor` work on a project that does not use `toxi-db`. The framework's promise is that the data layer is yours, and `toxi new --type bare` scaffolds for it, but these five went straight to `toxi_db::DbPool`, so a project on Cassandra, ScyllaDB, SurrealDB, MongoDB or plain sqlx got the scaffolding and lost the running: `toxi migrate run` died at the connect, and `doctor` called a healthy project broken because the url was not one of the three toxi-db opens. A `[migrations]` or `[seeds]` table in `toxi.toml` now names the command that runs them instead, with the directory, the extension and the url substituted into it as `{dir}`, `{ext}` and `{url}` and handed down as `TOXI_MIGRATIONS_DIR`, `TOXI_SEEDS_DIR` and `DATABASE_URL`, alongside everything else `toxi.toml` injects. Against a ScyllaDB 6.2 cluster, `toxi new rooms --type bare` plus eleven lines of configuration gives a working `toxi generate migration`, `migrate run`, `migrate status`, `seed run` and `migrate revert`. The tool's own output and exit status come through: a missing `diesel` exits 127 with `sh: 1: diesel: not found`, and a script that exits 3 exits 3. Projects with no such table are unchanged, down to the bytes the generators write. `toxi make-migrations` is the one command with no second mode, since it diffs `#[derive(Model)]` structs through toxi-db's inspector, and it says so rather than connecting to the wrong thing. [docs/foreign-databases.md](docs/foreign-databases.md) has the worked example.

- `toxi queue work`, `list`, `dlq` and `clear` talk to the queue the application talks to. Each built a fresh in-process `Queue::memory()` for the length of the command, never read `[queue]` from `toxi.toml` and never opened a connection, so `list` and `dlq` reported on a queue that had existed for a few milliseconds and always came back empty, and `clear` emptied that and reported success. They now build the configured backend, Redis or Postgres, and `list` counts rows in the store rather than printing this process's own gauges: against a Redis queue holding six jobs it reported pending 0, running 0, dead letter 0, and now reports 4, 1 and 1. A `driver` of `"memory"`, or no `[queue]` section, is reported as unconfigured and exits 1, since a queue inside one process is nothing another process can read.

- `toxi build --out-dir <dir>` works. The flag was passed through to cargo, which has renamed it, so the build stopped at `error: unexpected argument '--out-dir' found`. Passing the new name instead would not have helped: `--artifact-dir` is still nightly only, so on a stable toolchain it fails with `the --artifact-dir flag is unstable`. `toxi build` now does the copy itself, reading what cargo reports building off its JSON message stream and copying the binaries and loadable libraries of the packages in the tree. Diagnostics are unchanged, since those come back on stderr.

- `toxi run <file.rs>` runs a standalone script. The temporary project it builds pinned `toxi` to the CLI's own version with the sibling crates at `"*"`, all from crates.io, and the 4 series is not published, so every standalone run died at the resolver with `failed to select a version for the requirement toxi = "^4.0.0"`. The generated manifest now carries a `[patch.crates-io]` section pointing each toxi crate at its repository, the same patch the CI workflow and the scaffold tests use, with a comment saying it comes out once 4.0.0 is published.
- `toxi run` prints the version it actually is. The banner was a hardcoded `Toxi Runner v3.1.0` on a 4.0.0 binary.

- `toxi new <name>` without `--type` opened an interactive menu unconditionally, so in CI, a Dockerfile or anything else without a terminal it failed with `IO error: not a terminal` and said nothing about the flag that would have worked. It now detects a non-interactive stdin and exits with a message naming `--type`, listing every value it takes and showing a working command. The menu is unchanged where there is a terminal. The invalid-value message lists the same set, from the same place.

### Added

- `toxi new --type microservice` scaffolds what a deployment actually asks for: `/healthz` and `/readyz` that answer different questions, a SIGTERM handler that fails readiness before the listener closes, `drain_delay` and `shutdown_timeout` read from the environment, settings from env vars, JSON logs behind `LOG_FORMAT=json`, request ids propagated through `RequestIdLayer` under `LoggerLayer`, a `clients.rs` with a deadline on every outbound call and a retry that fires on connection refused and not on a timeout, the `grpc` feature on for the hops between services, a Dockerfile that produces a 12 MB distroless image running as `nonroot`, and `k8s/deployment.yaml` with the probes, the grace period and the drain lined up.
- `toxi new --type serverless` scaffolds a function that runs on Lambda. `main.rs` polls the runtime API when `AWS_LAMBDA_RUNTIME_API` is set and serves HTTP otherwise, `TOXI_HANDLER` picks between the api, event and cron entry points so one image backs three functions, and the project ships a `Dockerfile` that builds a static musl binary into `${LAMBDA_RUNTIME_DIR}/bootstrap` on `provided.al2023`. The generated test drives an API Gateway payload through the router without AWS. The function runs on a current-thread runtime with one accept loop, tokio is cut to the five features the handlers use, and the `dist` profile strips symbols and optimises for size: 2.87 MB static binary, 2.2 MB resident, 1.3 ms from exec to the first poll of the runtime API, measured against AWS's runtime interface emulator.

- `toxi new <name> --type bare`, also spelled `byo`, and the fifth entry in the interactive menu. It scaffolds `toxi = { version = "4", default-features = false }` and one `src/main.rs`: no ORM dependency, no models directory, no migrations or seeds directory, no `[database]` section in `toxi.toml`, and no `toxi migrate` in the next steps. The generated `main.rs` shows the three handler return types, and the Cargo.toml says where to add the data layer you actually want.

### Fixed

- `toxi deploy --target aws-lambda` wrote a Dockerfile that could not build and, had it built, would not have run: the binary path was the literal `<YOUR_PROJECT>`, and the bootstrap landed at `/bootstrap` while the `provided.al2023` base image execs `${LAMBDA_RUNTIME_DIR}/bootstrap` and nothing else. The name is read out of `Cargo.toml` now, the bootstrap goes where the base image looks, and the push script invokes the image against the runtime interface emulator before it touches ECR.
- `toxi deploy --target docker` left the server bound to loopback, so the image published a port that answered nothing, and ran as root. It sets `SERVER_HOST`, runs as `nonroot` on a distroless base, and the compose file gives the container a 30 second stop grace period so a rolling restart can drain.

### Changed

- Needs the 4 line of toxi-db, toxi-config and toxi-queue, which are the three sibling crates it imports.
- `toxi-auth`, `toxi-middleware`, `toxi-core`, `hyper`, `http-body-util`, `bytes` and `proc-macro2` are gone from the manifest. Nothing in the CLI referred to any of them: the toxi names appear only inside the scaffold template strings in `commands/new` and `commands/run`, which are strings written to a generated project's manifest and not imports. Cargo warned about two of the seven on every build. The lock file loses 531 lines, and `hyper` with its body and byte crates is no longer compiled to install a code generator.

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
