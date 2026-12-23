//! Which tool runs this project's migrations and seeds.
//!
//! `toxi-db` unless `toxi.toml` says otherwise. A `[migrations]` or `[seeds]`
//! table naming commands switches those commands over to the named tool, with
//! the directory and the database url handed down in the environment.
//!
//! The child also inherits every value `toxi.toml` injects into the
//! environment, so `[cassandra] hosts = "..."` reaches the tool as
//! `CASSANDRA_HOSTS` without this module knowing Cassandra exists.

use std::collections::BTreeMap;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;

type Fallible<T> = Result<T, Box<dyn Error>>;

/// A declared command: one shell line, or an argv list that skips the shell.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Spec {
    Line(String),
    Argv(Vec<String>),
}

impl Spec {
    pub fn printable(&self) -> String {
        match self {
            Spec::Line(line) => line.clone(),
            Spec::Argv(argv) => argv.join(" "),
        }
    }

    /// The first word, which is the thing that has to exist. A shell line
    /// that opens with `VAR=value` is nobody's binary, so it gets no answer.
    pub fn program(&self) -> Option<String> {
        let first = match self {
            Spec::Line(line) => line.split_whitespace().next()?,
            Spec::Argv(argv) => argv.first()?.as_str(),
        };
        if first.contains('=') {
            return None;
        }
        Some(first.to_string())
    }
}

#[derive(Debug, Default, Deserialize)]
struct MigrationsSection {
    runner: Option<String>,
    dir: Option<String>,
    extension: Option<String>,
    template: Option<String>,
    run: Option<Spec>,
    revert: Option<Spec>,
    status: Option<Spec>,
    #[serde(flatten)]
    rest: BTreeMap<String, toml::Value>,
}

#[derive(Debug, Default, Deserialize)]
struct SeedsSection {
    dir: Option<String>,
    extension: Option<String>,
    template: Option<String>,
    run: Option<Spec>,
    #[serde(flatten)]
    rest: BTreeMap<String, toml::Value>,
}

/// Where files of one kind live and what they are called.
#[derive(Debug, Clone)]
pub struct Files {
    pub dir: PathBuf,
    pub extension: String,
    pub template: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Verb {
    Run,
    Revert,
    Status,
    Seed,
}

impl Verb {
    pub const ALL: [Verb; 4] = [Verb::Run, Verb::Revert, Verb::Status, Verb::Seed];

    /// How doctor names the row.
    pub fn label(self) -> &'static str {
        match self {
            Verb::Run => "migrate run",
            Verb::Revert => "migrate revert",
            Verb::Status => "migrate status",
            Verb::Seed => "seed run",
        }
    }

    pub fn command(self) -> &'static str {
        match self {
            Verb::Run => "toxi migrate run",
            Verb::Revert => "toxi migrate revert",
            Verb::Status => "toxi migrate status",
            Verb::Seed => "toxi seed run",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Verb::Run => "[migrations] run",
            Verb::Revert => "[migrations] revert",
            Verb::Status => "[migrations] status",
            Verb::Seed => "[seeds] run",
        }
    }
}

#[derive(Debug)]
pub struct Runner {
    /// `runner = "command"`, which turns an unset verb into an error rather
    /// than a quiet fall back to toxi-db.
    forced: bool,
    declared: BTreeMap<&'static str, Spec>,
    pub migrations: Files,
    pub seeds: Files,
    pub unknown_keys: Vec<String>,
}

impl Runner {
    pub fn load() -> Fallible<Self> {
        let config = toxi_config::Config::load()?;
        let migrations: MigrationsSection = section(&config, "migrations")?;
        let seeds: SeedsSection = section(&config, "seeds")?;
        Self::assemble(migrations, seeds)
    }

    fn assemble(migrations: MigrationsSection, seeds: SeedsSection) -> Fallible<Self> {
        let mut declared = BTreeMap::new();
        for (verb, spec) in [
            (Verb::Run, &migrations.run),
            (Verb::Revert, &migrations.revert),
            (Verb::Status, &migrations.status),
            (Verb::Seed, &seeds.run),
        ] {
            if let Some(spec) = spec {
                if matches!(spec, Spec::Argv(argv) if argv.is_empty()) {
                    return Err(format!("{} is an empty list", verb.key()).into());
                }
                declared.insert(verb.key(), spec.clone());
            }
        }

        let forced = match migrations.runner.as_deref().map(str::trim) {
            None => false,
            Some("command") => true,
            Some("toxi-db") => {
                if let Some(key) = declared.keys().next() {
                    return Err(format!(
                        "[migrations] runner is \"toxi-db\", and {key} names a command. \
                         Pick one: drop the command, or set runner = \"command\"."
                    )
                    .into());
                }
                false
            }
            Some(other) => {
                return Err(format!(
                    "[migrations] runner is {other:?}. It takes \"toxi-db\", the default, \
                     or \"command\"."
                )
                .into())
            }
        };

        let mut unknown_keys: Vec<String> = migrations
            .rest
            .keys()
            .map(|k| format!("[migrations] {k}"))
            .chain(seeds.rest.keys().map(|k| format!("[seeds] {k}")))
            .collect();
        unknown_keys.sort();

        Ok(Self {
            forced,
            declared,
            migrations: Files {
                dir: PathBuf::from(dir_or(migrations.dir, "migrations")),
                extension: ext_or(migrations.extension, "sql"),
                template: migrations.template.map(PathBuf::from),
            },
            seeds: Files {
                dir: PathBuf::from(dir_or(seeds.dir, "seeds")),
                extension: ext_or(seeds.extension, "sql"),
                template: seeds.template.map(PathBuf::from),
            },
            unknown_keys,
        })
    }

    pub fn spec(&self, verb: Verb) -> Option<&Spec> {
        self.declared.get(verb.key())
    }

    /// True when this verb goes to a declared command instead of toxi-db.
    pub fn is_declared(&self, verb: Verb) -> bool {
        self.spec(verb).is_some()
    }

    /// Any declared command at all, which is what makes a project non-toxi-db.
    pub fn any_declared(&self) -> bool {
        self.forced || !self.declared.is_empty()
    }

    /// True when this verb must not fall back to toxi-db.
    pub fn handles(&self, verb: Verb) -> bool {
        self.forced || self.is_declared(verb)
    }

    /// What `verb` cannot do here, in words, or `None` when it can.
    pub fn refusal(&self, verb: Verb) -> Option<String> {
        if !self.forced || self.is_declared(verb) {
            return None;
        }
        Some(format!(
            "`{}` is not configured. [migrations] runner is \"command\", and no \
             `{}` is set in toxi.toml, so this project has no way to answer it. \
             Set it, or run the tool directly.",
            verb.command(),
            verb.key()
        ))
    }

    /// Hand the verb to the declared command. Exits with the tool's own status.
    pub fn dispatch(&self, verb: Verb) -> Fallible<()> {
        if let Some(refusal) = self.refusal(verb) {
            return Err(refusal.into());
        }
        let spec = self.spec(verb).ok_or("no command declared")?;
        self.exec(spec)
    }

    /// `{dir}`, `{seeds}`, `{ext}` and `{url}` in a declared command.
    ///
    /// Braces, not `$VAR`: toxi.toml expands `$VAR` itself while it is being
    /// read, long before this process has worked out where the migrations
    /// live. Inside a script `$TOXI_MIGRATIONS_DIR` is read at run time and
    /// works as it looks.
    fn substitute(&self, text: &str, url: Option<&str>) -> Fallible<String> {
        let mut out = text
            .replace("{dir}", &self.migrations.dir.display().to_string())
            .replace("{seeds}", &self.seeds.dir.display().to_string())
            .replace("{ext}", &self.migrations.extension);
        if out.contains("{url}") {
            let url = url.ok_or(
                "the declared command uses {url}, and no database url is set. \
                 Set [database] url in toxi.toml, or DATABASE_URL.",
            )?;
            out = out.replace("{url}", url);
        }
        Ok(out)
    }

    fn render(&self, spec: &Spec, url: Option<&str>) -> Fallible<Spec> {
        Ok(match spec {
            Spec::Line(line) => Spec::Line(self.substitute(line, url)?),
            Spec::Argv(argv) => Spec::Argv(
                argv.iter()
                    .map(|a| self.substitute(a, url))
                    .collect::<Fallible<Vec<_>>>()?,
            ),
        })
    }

    /// The command as it will run, with the url left as `{url}`.
    pub fn display(&self, spec: &Spec) -> String {
        self.render(spec, Some("{url}"))
            .map(|s| s.printable())
            .unwrap_or_else(|_| spec.printable())
    }

    fn exec(&self, spec: &Spec) -> Fallible<()> {
        let url = crate::commands::sql_script::load_database_url().ok();
        // The echoed line keeps `{url}` as written, so a password in the
        // connection string does not end up in a terminal scrollback.
        let shown = self.render(spec, Some("{url}"))?;
        let spec = &self.render(spec, url.as_deref())?;

        let mut command = match spec {
            Spec::Line(line) => {
                let mut c = Command::new(shell());
                c.arg(shell_flag()).arg(line);
                c
            }
            Spec::Argv(argv) => {
                let mut c = Command::new(&argv[0]);
                c.args(&argv[1..]);
                c
            }
        };
        self.apply_env(&mut command);

        println!("$ {}", shown.printable());
        let status = match command.status() {
            Ok(status) => status,
            Err(e) => {
                let program = match spec {
                    Spec::Line(_) => shell().to_string(),
                    Spec::Argv(argv) => argv[0].clone(),
                };
                return Err(format!("could not start `{program}`: {e}").into());
            }
        };

        if !status.success() {
            // The tool has already said why on its own stderr. Carry its exit
            // code out rather than flattening everything to 1.
            let code = status.code().unwrap_or(1);
            eprintln!("{} exited with status {code}", shown.printable());
            std::process::exit(code);
        }
        Ok(())
    }

    pub fn apply_env(&self, command: &mut Command) {
        command.env("TOXI_MIGRATIONS_DIR", absolute(&self.migrations.dir));
        command.env("TOXI_MIGRATION_EXT", &self.migrations.extension);
        command.env("TOXI_SEEDS_DIR", absolute(&self.seeds.dir));
        command.env("TOXI_SEED_EXT", &self.seeds.extension);
        if let Ok(url) = crate::commands::sql_script::load_database_url() {
            command.env("TOXI_DATABASE_URL", &url);
            command.env("DATABASE_URL", &url);
        }
    }
}

fn section<T: Default + for<'de> Deserialize<'de>>(
    config: &toxi_config::Config,
    name: &str,
) -> Fallible<T> {
    match config.custom.get(name) {
        Some(value) => value
            .clone()
            .try_into()
            .map_err(|e| format!("[{name}] in toxi.toml: {e}").into()),
        None => Ok(T::default()),
    }
}

fn dir_or(value: Option<String>, fallback: &str) -> String {
    match value {
        Some(v) if !v.trim().is_empty() => v.trim().to_string(),
        _ => fallback.to_string(),
    }
}

fn ext_or(value: Option<String>, fallback: &str) -> String {
    let raw = dir_or(value, fallback);
    raw.trim_start_matches('.').to_string()
}

fn absolute(path: &Path) -> PathBuf {
    if path.is_absolute() {
        return path.to_path_buf();
    }
    std::env::current_dir()
        .map(|cwd| cwd.join(path))
        .unwrap_or_else(|_| path.to_path_buf())
}

#[cfg(unix)]
fn shell() -> &'static str {
    "sh"
}

#[cfg(unix)]
fn shell_flag() -> &'static str {
    "-c"
}

#[cfg(windows)]
fn shell() -> &'static str {
    "cmd"
}

#[cfg(windows)]
fn shell_flag() -> &'static str {
    "/C"
}

#[cfg(test)]
mod tests;
