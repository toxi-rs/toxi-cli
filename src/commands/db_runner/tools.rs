//! Known migration tools. `[migrations] tool = "diesel"` (or what Cargo.toml
//! implies) fills in every verb so nothing has to be spelled out.

use std::path::{Path, PathBuf};

use super::{Spec, Verb};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Diesel,
    SeaOrm,
    Sqlx,
    Refinery,
}

impl Tool {
    pub const NAMES: &'static str = "\"toxi-db\", \"diesel\", \"sea-orm\", \"sqlx\", \"refinery\" or \"command\"";

    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().replace('_', "-").as_str() {
            "diesel" | "diesel-cli" | "diesel-async" => Some(Self::Diesel),
            "sea-orm" | "seaorm" | "sea-orm-cli" => Some(Self::SeaOrm),
            "sqlx" | "sqlx-cli" => Some(Self::Sqlx),
            "refinery" | "refinery-cli" => Some(Self::Refinery),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Diesel => "diesel",
            Self::SeaOrm => "sea-orm",
            Self::Sqlx => "sqlx",
            Self::Refinery => "refinery",
        }
    }

    pub fn default_dir(self) -> &'static str {
        match self {
            // sea-orm keeps its migrations in a crate of their own.
            Self::SeaOrm => "migration",
            _ => "migrations",
        }
    }

    /// The binary every preset runs, and how to get it.
    pub fn program(self) -> &'static str {
        match self {
            Self::Diesel => "diesel",
            Self::SeaOrm => "cargo",
            Self::Sqlx => "sqlx",
            Self::Refinery => "refinery",
        }
    }

    pub fn install_hint(self) -> &'static str {
        match self {
            Self::Diesel => {
                "cargo install diesel_cli --no-default-features --features postgres,sqlite\n\
                 (pick the backends you use; mysql is the third)"
            }
            Self::SeaOrm => "cargo comes with Rust: https://rustup.rs",
            Self::Sqlx => {
                "cargo install sqlx-cli --no-default-features --features rustls,postgres,sqlite,mysql"
            }
            Self::Refinery => "cargo install refinery_cli",
        }
    }

    pub fn preset(self, verb: Verb) -> Option<Spec> {
        let argv = |a: &[&str]| Some(Spec::Argv(a.iter().map(|s| s.to_string()).collect()));
        // sea-orm's migration binary writes new files into its working
        // directory, so every verb runs from inside the crate.
        let sea = |sub: &str| Some(Spec::Line(format!("cd \"{{dir}}\" && cargo run --quiet -- {sub}")));
        match (self, verb) {
            (Self::Diesel, Verb::Run) => argv(&["diesel", "migration", "run", "--migration-dir", "{dir}"]),
            (Self::Diesel, Verb::Revert) => argv(&["diesel", "migration", "revert", "--migration-dir", "{dir}"]),
            (Self::Diesel, Verb::Status) => argv(&["diesel", "migration", "list", "--migration-dir", "{dir}"]),
            (Self::Diesel, Verb::New) => argv(&["diesel", "migration", "generate", "--migration-dir", "{dir}", "{name}"]),
            (Self::SeaOrm, Verb::Run) => sea("up"),
            (Self::SeaOrm, Verb::Revert) => sea("down"),
            (Self::SeaOrm, Verb::Status) => sea("status"),
            (Self::SeaOrm, Verb::New) => sea("generate {name}"),
            (Self::Sqlx, Verb::Run) => argv(&["sqlx", "migrate", "run", "--source", "{dir}"]),
            (Self::Sqlx, Verb::Revert) => argv(&["sqlx", "migrate", "revert", "--source", "{dir}"]),
            (Self::Sqlx, Verb::Status) => argv(&["sqlx", "migrate", "info", "--source", "{dir}"]),
            (Self::Sqlx, Verb::New) => argv(&["sqlx", "migrate", "add", "-r", "--source", "{dir}", "{name}"]),
            (Self::Refinery, Verb::Run) => argv(&["refinery", "migrate", "-e", "DATABASE_URL", "-p", "{dir}"]),
            _ => None,
        }
    }

    /// Why this tool cannot answer `verb`, when it cannot.
    pub fn cannot(self, verb: Verb) -> Option<&'static str> {
        match (self, verb) {
            (Self::Refinery, Verb::Revert) => Some(
                "refinery has no down migrations. Undo a change with a new forward \
                 migration: `toxi generate migration <name>`.",
            ),
            (Self::Refinery, Verb::Status) => Some(
                "refinery_cli has no status command. The applied versions are in the \
                 refinery_schema_history table.",
            ),
            _ => None,
        }
    }

    /// Guess the tool from the project's Cargo.toml.
    ///
    /// diesel, sea-orm and refinery are unambiguous. sqlx only counts when
    /// toxi-db is not in the build, since toxi-db sits on sqlx too.
    pub fn detect(manifest: &str) -> Option<Self> {
        let doc: toml::Value = toml::from_str(manifest).ok()?;
        let deps = doc.get("dependencies")?.as_table()?;
        let has = |name: &str| deps.contains_key(name);
        if has("diesel") || has("diesel-async") || has("diesel_migrations") {
            return Some(Self::Diesel);
        }
        if has("sea-orm") || has("sea-orm-migration") {
            return Some(Self::SeaOrm);
        }
        if has("refinery") {
            return Some(Self::Refinery);
        }
        if has("sqlx") && !toxi_db_in_build(deps) {
            return Some(Self::Sqlx);
        }
        None
    }

    /// Something `preset` cannot express before the tool even starts.
    pub fn precheck(self, dir: &Path) -> Result<(), String> {
        if self == Self::SeaOrm && !dir.join("Cargo.toml").exists() {
            return Err(format!(
                "sea-orm migrations live in a crate, and {} has no Cargo.toml. \
                 Create it with `sea-orm-cli migrate init`, or set [migrations] dir \
                 to where it is.",
                dir.display()
            ));
        }
        Ok(())
    }
}

/// Whether this Cargo.toml builds toxi-db, directly or through the facade.
pub fn toxi_db_in_manifest(manifest: &str) -> bool {
    let Ok(doc) = toml::from_str::<toml::Value>(manifest) else { return false };
    doc.get("dependencies").and_then(|d| d.as_table()).is_some_and(toxi_db_in_build)
}

fn toxi_db_in_build(deps: &toml::map::Map<String, toml::Value>) -> bool {
    if deps.contains_key("toxi-db") {
        return true;
    }
    match deps.get("toxi") {
        None => false,
        Some(toml::Value::String(_)) => true, // default features include database
        Some(toml::Value::Table(t)) => {
            let defaults = t.get("default-features").and_then(|v| v.as_bool()).unwrap_or(true);
            let asked = t
                .get("features")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().any(|f| matches!(f.as_str(), Some("database" | "full" | "sqlx-full"))))
                .unwrap_or(false);
            defaults || asked
        }
        Some(_) => false,
    }
}

/// refinery names files `V{n}__{name}.sql`. Next number after the highest.
pub fn refinery_new(dir: &Path, name: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let mut top = 0u64;
    for entry in std::fs::read_dir(dir)? {
        let file = entry?.file_name();
        let file = file.to_string_lossy();
        if let Some(rest) = file.strip_prefix('V').or_else(|| file.strip_prefix('U')) {
            if let Some((n, _)) = rest.split_once("__") {
                top = top.max(n.parse().unwrap_or(0));
            }
        }
    }
    let path = dir.join(format!("V{}__{}.sql", top + 1, name.to_lowercase()));
    std::fs::write(&path, format!("-- {name}\n"))?;
    Ok(path)
}

/// Where `program` would run from, if anywhere.
pub fn on_path(program: &str) -> bool {
    if program.contains(std::path::MAIN_SEPARATOR) || program.contains('/') {
        return Path::new(program).exists();
    }
    let Some(paths) = std::env::var_os("PATH") else { return false };
    std::env::split_paths(&paths).any(|dir| {
        let candidate = dir.join(program);
        candidate.is_file() || (cfg!(windows) && candidate.with_extension("exe").is_file())
    })
}

/// `sqlite://data.db?mode=rwc` as `sqlite:///abs/data.db?mode=rwc`.
pub fn absolute_sqlite(url: &str, root: &Path) -> String {
    let Some(rest) = url.strip_prefix("sqlite://").or_else(|| url.strip_prefix("sqlite:")) else {
        return url.to_string();
    };
    let (path, query) = match rest.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (rest, None),
    };
    if path.is_empty() || path.starts_with('/') || path.starts_with(':') || path.starts_with("file:") {
        return url.to_string();
    }
    let path = path.strip_prefix("./").unwrap_or(path);
    let full = root.join(path);
    match query {
        Some(q) => format!("sqlite://{}?{q}", full.display()),
        None => format!("sqlite://{}", full.display()),
    }
}
