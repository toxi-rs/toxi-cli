# toxi-cli

The `toxi` command: scaffold a project, run it with reload, make and run
migrations, generate code, and build for deployment. The package is
`toxi-cli`; the binary it installs is `toxi`.

```bash
cargo install toxi-cli
```

```bash
toxi new my-app
cd my-app
toxi dev
```

`toxi new` takes `--type api`, `fullstack`, `microservice`, `serverless`
or `bare`. `bare` is HTTP and nothing else: no ORM dependency, no models
or migrations directories, no prescribed layout, so you bring the data
layer you want.
`toxi dev` runs a development server with reload; `toxi serve` runs the
release build. Both take `--host`, `--port` and `--env` overrides.

Database: `toxi migrate run`, `toxi migrate create <name>`,
`toxi migrate revert`, `toxi migrate status`, and `toxi seed run`.
`toxi make-migrations` writes one by diffing your models against the live
schema, with `--dry-run` to see the SQL before anything is written.

Jobs: `toxi queue work`, `toxi queue list`, `toxi queue dlq`,
`toxi queue clear`.

The rest: `toxi generate` for scaffolding, `toxi tinker` for a REPL against
your project, `toxi doctor` for a health check, `toxi build` for a release
build with artifact copying, `toxi profile <url>` for a quick load test,
`toxi run file.rs` to run a single file as a script, `toxi deploy --target
aws-lambda|docker|cloudflare`, and `toxi pm2 start|stop|list|info|monitor`
for process management.
`toxi --help` lists everything with its flags.

The CLI pins the 4 line of toxi-core, toxi-db, toxi-auth, toxi-config,
toxi-middleware and toxi-queue, so a project it scaffolds is a 4.x project.

[Docs](https://rust-toxi.dev/docs/toxi-cli) ·
[Repo](https://github.com/toxi-rs/toxi-cli) ·
[Changelog](https://github.com/toxi-rs/toxi-cli/blob/main/CHANGELOG.md)
