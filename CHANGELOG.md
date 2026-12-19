# <div align="center"> CHANGELOG</div>

All notable changes to this project will be documented in this file.

This project adheres to [Keep a Changelog](https://keepachangelog.com/en/1.0.0/).

---

## 4.0.0 - 2026-12-18

### Added

- `toxi new <name> --type bare`, also spelled `byo`, and the fifth entry in the interactive menu. It scaffolds `toxi = { version = "4", default-features = false }` and one `src/main.rs`: no ORM dependency, no models directory, no migrations or seeds directory, no `[database]` section in `toxi.toml`, and no `toxi migrate` in the next steps. The generated `main.rs` shows the three handler return types, and the Cargo.toml says where to add the data layer you actually want.

### Changed

- Needs the 4 line of toxi-core, toxi-db, toxi-auth, toxi-config, toxi-middleware and toxi-queue.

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
