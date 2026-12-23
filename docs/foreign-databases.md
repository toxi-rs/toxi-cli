# A database the framework does not know about

`toxi migrate` and `toxi seed` run `toxi-db` by default. A `[migrations]`
or `[seeds]` table in `toxi.toml` points them at something else instead: a
command you name, run with the migration directory and the database url in
its environment. Cassandra, ScyllaDB, SurrealDB, MongoDB, sqlx, diesel,
golang-migrate, a shell script. If it has a command line, the CLI can
drive it.

A project with no such table is untouched, so everything below is opt in.

Everything on this page was run end to end against ScyllaDB 6.2 and
Postgres 17. The output is what the commands printed.

## The shape of it

```toml
[migrations]
runner = "command"      # or "toxi-db", the default
dir = "db/migrations"   # default "migrations"
extension = "cql"       # default "sql"; what `toxi generate migration` writes
template = "db/migration.tmpl"   # optional, see below
run = "./scripts/cql-migrate.sh run"
revert = "./scripts/cql-migrate.sh revert"
status = "./scripts/cql-migrate.sh status"

[seeds]
dir = "db/seeds"
extension = "cql"
run = "./scripts/cql-seed.sh"
```

| Key | |
|---|---|
| `runner` | `"toxi-db"` or `"command"`. Leave it out and each verb uses its command if one is named and toxi-db otherwise |
| `dir`, `extension` | where the files live and what they are called. `toxi generate migration` and `toxi seed run` both read these |
| `template` | a file whose contents `toxi generate migration` writes, with `{{name}}` and `{{timestamp}}` filled in |
| `run`, `revert`, `status` | what `toxi migrate run`, `revert` and `status` run |
| `[seeds] run` | what `toxi seed run` runs |

A command is a string, which goes through `sh -c` so pipes and `&&` work,
or a list, which is exec'd with no shell in between:

```toml
run = "cqlsh -f db/migrations/001.cql && echo done"
run = ["cqlsh", "-f", "db/migrations/001.cql"]
```

Setting `runner = "command"` makes the unconfigured verbs refuse rather
than quietly fall back to toxi-db, which is usually what you want once the
database is not one toxi-db speaks.

## What the command is told

Four variables, in braces, are substituted into the command before it runs:

| | |
|---|---|
| `{dir}` | the migrations directory |
| `{seeds}` | the seeds directory |
| `{ext}` | the migration extension, without the dot |
| `{url}` | the database url |

Braces rather than `$VAR` because `toxi.toml` expands `$VAR` itself while
the file is being read, long before anything knows where the migrations
live.

The child process gets them as environment variables too, which is what a
script should read:

| | |
|---|---|
| `TOXI_MIGRATIONS_DIR` | absolute path to the migrations directory |
| `TOXI_MIGRATION_EXT` | the migration extension |
| `TOXI_SEEDS_DIR`, `TOXI_SEED_EXT` | the same two for seeds |
| `DATABASE_URL`, `TOXI_DATABASE_URL` | the url, when one is configured |

It also inherits everything `toxi.toml` already injects into the
environment, which is every table in the file flattened into uppercase
names. That is the part that makes a database nobody anticipated work:

```toml
[scylla]
cqlsh = "docker exec -i toxicass cqlsh"
keyspace = "rooms"
```

reaches the script as `SCYLLA_CQLSH` and `SCYLLA_KEYSPACE` without the CLI
knowing Scylla exists.

The command's stdout and stderr are yours, and its exit status is the
CLI's:

```text
$ toxi migrate run
$ diesel migration run
sh: 1: diesel: not found
diesel migration run exited with status 127
$ echo $?
127
```

## Worked example: ScyllaDB

A bare project, a `cqlsh` wrapper, and `toxi migrate` driving it.

### Scaffold

```text
$ toxi new rooms --type bare
Initializing new Toxi project: rooms
Creating Bare HTTP Service...

Project created successfully!

Next steps:
  cd rooms
  toxi dev
```

### Configure

Append to `toxi.toml`:

```toml
[migrations]
runner = "command"
dir = "db/migrations"
extension = "cql"
run = "./scripts/cql-migrate.sh run"
revert = "./scripts/cql-migrate.sh revert"
status = "./scripts/cql-migrate.sh status"

[seeds]
dir = "db/seeds"
extension = "cql"
run = "./scripts/cql-seed.sh"

[scylla]
cqlsh = "docker exec -i toxicass cqlsh"
keyspace = "rooms"
```

`cqlsh = "cqlsh"` if it is on your `PATH`. The `docker exec` form above is
what the lab box needed.

### The runner

CQL has no migration tracking of its own, so the script keeps a
`schema_migrations` table. `scripts/cql-migrate.sh`:

```sh
#!/bin/sh
# Runs this project's CQL migrations. toxi hands down TOXI_MIGRATIONS_DIR and
# TOXI_MIGRATION_EXT; SCYLLA_CQLSH and SCYLLA_KEYSPACE come from [scylla] in
# toxi.toml, which toxi exports before it starts us.
set -eu

CQLSH=${SCYLLA_CQLSH:-cqlsh}
KEYSPACE=${SCYLLA_KEYSPACE:-app}
DIR=${TOXI_MIGRATIONS_DIR:-migrations}
EXT=${TOXI_MIGRATION_EXT:-cql}

cql() { $CQLSH --no-color "$@"; }

bootstrap() {
  cql >/dev/null <<SQL
CREATE KEYSPACE IF NOT EXISTS $KEYSPACE
  WITH replication = {'class': 'SimpleStrategy', 'replication_factor': 1};
CREATE TABLE IF NOT EXISTS $KEYSPACE.schema_migrations (
  version text PRIMARY KEY,
  applied_at timestamp
);
SQL
}

applied() {
  cql -e "SELECT version FROM $KEYSPACE.schema_migrations;" |
    sed -n 's/^ *\([0-9]\{14\}_[A-Za-z0-9_]*\) *$/\1/p' | sort
}

# The up or down half of one file, by its marker.
section() {
  awk -v want="-- migrate:$1" '
    /^-- migrate:/ { on = ($0 == want); next }
    on { print }
  ' "$2"
}

versions() {
  for file in "$DIR"/*."$EXT"; do
    [ -e "$file" ] || continue
    basename "$file" ".$EXT"
  done | sort
}

bootstrap
done_list=$(applied)

case "${1:?usage: cql-migrate.sh run|revert|status}" in
run)
  ran=0
  for version in $(versions); do
    echo "$done_list" | grep -qx "$version" && continue
    echo "applying $version"
    section up "$DIR/$version.$EXT" | cql
    cql -e "INSERT INTO $KEYSPACE.schema_migrations (version, applied_at)
            VALUES ('$version', toTimestamp(now()));" >/dev/null
    ran=$((ran + 1))
  done
  [ "$ran" -eq 0 ] && echo "nothing pending" || echo "applied $ran"
  ;;
revert)
  last=$(echo "$done_list" | tail -n 1)
  [ -n "$last" ] || { echo "nothing to revert"; exit 0; }
  echo "reverting $last"
  section down "$DIR/$last.$EXT" | cql
  cql -e "DELETE FROM $KEYSPACE.schema_migrations WHERE version = '$last';" >/dev/null
  ;;
status)
  for version in $(versions); do
    if echo "$done_list" | grep -qx "$version"; then
      echo "applied  $version"
    else
      echo "pending  $version"
    fi
  done
  ;;
*)
  echo "unknown command: $1" >&2
  exit 2
  ;;
esac
```

And `scripts/cql-seed.sh`:

```sh
#!/bin/sh
# Pipes every seed file through cqlsh, in filename order.
set -eu
CQLSH=${SCYLLA_CQLSH:-cqlsh}
KEYSPACE=${SCYLLA_KEYSPACE:-app}
DIR=${TOXI_SEEDS_DIR:-seeds}
EXT=${TOXI_SEED_EXT:-cql}

for file in "$DIR"/*."$EXT"; do
  [ -e "$file" ] || { echo "no seed files in $DIR"; exit 0; }
  echo "seeding $(basename "$file")"
  $CQLSH --no-color -k "$KEYSPACE" < "$file"
done
```

`chmod +x scripts/*.sh`.

### Write a migration

```text
$ toxi generate migration create_rooms
✅ Created migration: db/migrations/20261223134041_create_rooms.cql

Edit the migration file to add SQL:
  - Add your UP migration after '-- migrate:up'
  - Add your DOWN migration after '-- migrate:down'
```

`.cql`, in `db/migrations`, because that is what the table said. The file
it writes:

```text
-- Generated by `toxi generate migration create_rooms`.
-- Write the forward change below.
-- migrate:up


-- Write the rollback that undoes the change below.
-- migrate:down

```

`--` opens a comment in CQL as it does in SQL, so the markers the script
greps for cost nothing. Fill it in:

```sql
-- migrate:up
CREATE TABLE rooms.rooms (
  id uuid PRIMARY KEY,
  name text,
  seats int
);

-- migrate:down
DROP TABLE rooms.rooms;
```

### Run it

```text
$ toxi migrate status
$ ./scripts/cql-migrate.sh status
pending  20261223134041_create_rooms

$ toxi migrate run
$ ./scripts/cql-migrate.sh run
applying 20261223134041_create_rooms
applied 1

$ toxi migrate status
$ ./scripts/cql-migrate.sh status
applied  20261223134041_create_rooms
```

The second line of each is the CLI echoing the command it is about to run,
so you can always see what actually happened.

Seeds the same way:

```text
$ toxi seed run
$ ./scripts/cql-seed.sh
seeding 20261223134041_rooms.cql
```

And in the cluster:

```text
$ cqlsh -e "SELECT name, seats FROM rooms.rooms;"

 name     | seats
----------+-------
   aurora |    12
 borealis |     4

(2 rows)
```

Rolling back:

```text
$ toxi migrate revert
$ ./scripts/cql-migrate.sh revert
reverting 20261223134041_create_rooms

$ cqlsh -e "SELECT * FROM rooms.rooms;"
<stdin>:1:InvalidRequest: Error from server: code=2200 [Invalid query] message="unconfigured table rooms"
```

### What doctor says

```text
$ toxi doctor

toxi doctor

  ok rustc           rustc 1.100.1 (20ddd0171 2026-11-25)
  ok cargo           cargo 1.100.1 (3acc79c0c 2026-11-05)
  ok linker          mold, builds will use it
  ok project         /home/ubuntu/dbrunwork/proofs/rooms
  ok toxi.toml       present
  ok runner          commands named in toxi.toml
  ok migrate run     ./scripts/cql-migrate.sh run
  ok migrate revert  ./scripts/cql-migrate.sh revert
  ok migrate status  ./scripts/cql-migrate.sh status
  ok seed run        ./scripts/cql-seed.sh
  ok migrations      1 .cql file(s)
  ok seeds           1 .cql file(s)
  ok environment     production (production)
  ok listen          127.0.0.1:8080
  ok port            free
  ok database        no url; the configured runner carries its own connection details
  warn jwt secret      not set
                          sign-in tokens cannot be issued until JWT_SECRET is set

1 warning(s)
```

It names each command, checks the first word is on `PATH`, and does not
open a connection, because the url is the runner's business and toxi-db
only speaks Postgres, MySQL and SQLite.

## sqlx

Shorter, because sqlx-cli tracks its own migrations and reads
`DATABASE_URL` from the environment, which the CLI sets:

```toml
[database]
url = "postgres://toxi:toxi@127.0.0.1:10202/dbrun2"

[migrations]
dir = "db/migrations"
run = "sqlx migrate run --source {dir}"
revert = "sqlx migrate revert --source {dir}"
status = "sqlx migrate info --source {dir}"

[seeds]
dir = "db/seeds"
run = "./scripts/seed.sh"
```

```text
$ toxi migrate run
$ sqlx migrate run --source db/migrations
Applied 20261223133842/migrate create widgets (7.812343ms)

$ toxi migrate status
$ sqlx migrate info --source db/migrations
20261223133842/installed create widgets

$ toxi migrate revert
$ sqlx migrate revert --source db/migrations
Applied 20261223133842/revert create widgets (2.373894ms)
```

Create the files with `sqlx migrate add -r`, since sqlx wants its own
`.up.sql` and `.down.sql` pair. `toxi generate migration` is there for
tools that take one file.

## diesel, golang-migrate, SurrealDB, MongoDB

Same table, different line:

```toml
[migrations]
runner = "command"
dir = "migrations"
run = "diesel migration run --migration-dir {dir}"
revert = "diesel migration revert --migration-dir {dir}"
status = "diesel migration list --migration-dir {dir}"
```

```toml
[migrations]
runner = "command"
dir = "db/migrations"
run = "migrate -path {dir} -database {url} up"
revert = "migrate -path {dir} -database {url} down 1"
status = "migrate -path {dir} -database {url} version"
```

```toml
[migrations]
runner = "command"
dir = "db/migrations"
extension = "surql"
run = "surreal import --conn {url} --ns app --db app {dir}/all.surql"
```

```toml
[migrations]
runner = "command"
dir = "db/migrations"
extension = "js"
run = "migrate-mongo up"
status = "migrate-mongo status"
```

## What a declared runner cannot do

- **`toxi make-migrations`.** It diffs `#[derive(Model)]` structs against a
  live schema through toxi-db's inspector, which has nothing to say about a
  database toxi-db cannot open. It stops:

  ```text
  $ toxi make-migrations
  ✗ `toxi make-migrations` reads the schema through toxi-db, and this project's
    migrations are run by a command named in toxi.toml. Write the migration into
    db/migrations yourself, then `toxi migrate run`.
  ```

- **A verb you did not configure, under `runner = "command"`.** It says so
  and exits 1 rather than printing a status it cannot know:

  ```text
  $ toxi migrate status
  ✗ `toxi migrate status` is not configured. [migrations] runner is "command",
    and no `[migrations] status` is set in toxi.toml, so this project has no way
    to answer it. Set it, or run the tool directly.
  ```

- **Knowing what is applied.** The CLI does not track versions for a
  declared runner. The tool does, or your script does, as the Scylla one
  above does in `schema_migrations`.

## A trait instead

There is no `MigrationRunner` trait to implement, deliberately. `toxi` is a
binary you install, not a library your crate links into, so a trait
implementation in your crate is not something the installed CLI could
reach without dynamic loading across an unstable ABI. If you want the
migration logic in Rust rather than in shell, write it as a binary in your
own project and name that:

```toml
[migrations]
runner = "command"
run = "cargo run --quiet --bin migrate -- up"
revert = "cargo run --quiet --bin migrate -- down"
status = "cargo run --quiet --bin migrate -- status"
```

That is your code, your types and your driver crate, with none of the
machinery.
