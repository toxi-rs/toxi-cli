//! `toxi new --orm`: the bare layout with a data layer wired in.

use std::fs;
use std::path::Path;

mod diesel;
mod seaorm;
mod sqlx;

// SeaOrm is the project's name, not a stutter.
#[allow(clippy::enum_variant_names)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orm {
    Diesel,
    SeaOrm,
    Sqlx,
    ToxiDb,
    None,
}

pub const ORMS: &str = "diesel, seaorm, sqlx, toxi-db, none";

impl Orm {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().replace('_', "-").as_str() {
            "diesel" => Some(Self::Diesel),
            "seaorm" | "sea-orm" => Some(Self::SeaOrm),
            "sqlx" => Some(Self::Sqlx),
            "toxi-db" | "toxidb" | "toxi" => Some(Self::ToxiDb),
            "none" | "byo" => Some(Self::None),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Diesel => "Diesel",
            Self::SeaOrm => "SeaORM",
            Self::Sqlx => "sqlx",
            Self::ToxiDb => "toxi-db",
            Self::None => "no ORM",
        }
    }

    /// Wired in on top of the bare layout, rather than a project type of its own.
    pub fn is_foreign(self) -> bool {
        matches!(self, Self::Diesel | Self::SeaOrm | Self::Sqlx)
    }
}

/// Write the ORM's files over a freshly scaffolded bare project.
pub fn apply(root: &Path, orm: Orm) -> std::io::Result<()> {
    let (deps, toml) = match orm {
        Orm::Diesel => (diesel::DEPS, diesel::TOML),
        Orm::SeaOrm => (seaorm::DEPS, seaorm::TOML),
        Orm::Sqlx => (sqlx::DEPS, sqlx::TOML),
        Orm::ToxiDb | Orm::None => return Ok(()),
    };

    let manifest = root.join("Cargo.toml");
    let mut cargo = fs::read_to_string(&manifest)?;
    // The bare template's "your data layer goes here" note, and its own
    // thiserror line, give way to the real thing.
    if let (Some(a), Some(b)) = (cargo.find("\n# Your data layer goes here."), cargo.find("\ntokio = ")) {
        cargo.replace_range(a..b, deps.trim_end());
        cargo.insert(a + deps.trim_end().len(), '\n');
    }
    cargo = cargo.replace("\nthiserror = \"2\"\n\n[dev-dependencies]", "\n\n[dev-dependencies]");
    if orm == Orm::SeaOrm {
        cargo.push_str("\n[workspace]\nmembers = [\".\", \"migration\"]\n");
    }
    fs::write(&manifest, cargo)?;

    let config = root.join("toxi.toml");
    let mut text = fs::read_to_string(&config)?;
    if let Some(at) = text.find("\n# No [database] section") {
        text.truncate(at);
    }
    text.push_str(toml);
    fs::write(&config, text)?;

    let src = root.join("src");
    match orm {
        Orm::Diesel => {
            fs::write(src.join("main.rs"), diesel::MAIN)?;
            fs::write(src.join("schema.rs"), diesel::SCHEMA)?;
            fs::write(root.join("diesel.toml"), diesel::DIESEL_TOML)?;
            let m = root.join("migrations/2025-01-01-000001_create_widgets");
            fs::create_dir_all(&m)?;
            fs::write(m.join("up.sql"), diesel::UP)?;
            fs::write(m.join("down.sql"), diesel::DOWN)?;
        }
        Orm::Sqlx => {
            fs::write(src.join("main.rs"), sqlx::MAIN)?;
            let m = root.join("migrations");
            fs::create_dir_all(&m)?;
            fs::write(m.join("20250101000001_create_widgets.up.sql"), sqlx::UP)?;
            fs::write(m.join("20250101000001_create_widgets.down.sql"), sqlx::DOWN)?;
        }
        Orm::SeaOrm => {
            fs::write(src.join("main.rs"), seaorm::MAIN)?;
            fs::write(src.join("widget.rs"), seaorm::ENTITY)?;
            let m = root.join("migration");
            fs::create_dir_all(m.join("src"))?;
            fs::write(m.join("Cargo.toml"), seaorm::MIGRATION_CARGO)?;
            fs::write(m.join("src/lib.rs"), seaorm::MIGRATION_LIB)?;
            fs::write(m.join("src/main.rs"), seaorm::MIGRATION_MAIN)?;
            fs::write(m.join("src/m20250101_000001_create_widgets.rs"), seaorm::MIGRATION_FIRST)?;
        }
        Orm::ToxiDb | Orm::None => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_listed_orm_parses() {
        for name in ORMS.split(", ") {
            assert!(Orm::parse(name).is_some(), "{name}");
        }
        assert_eq!(Orm::parse("sea-orm"), Some(Orm::SeaOrm));
        assert!(Orm::parse("hibernate").is_none());
    }
}
