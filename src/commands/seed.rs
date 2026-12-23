use super::db_runner::{Runner, Verb};
use super::migrate::write_stub;
use super::sql_script::{load_database_url, split_sql_statements};
use std::fs;

type Fallible<T> = Result<T, Box<dyn std::error::Error>>;

pub fn create_seeder(name: &str) -> Fallible<()> {
    let runner = Runner::load()?;
    let path = write_stub(&runner.seeds, name, "seeder")?;

    println!("✅ Created seeder: {}", path.display());
    println!("\nEdit the file to add your seed data.");

    Ok(())
}

pub async fn run_seeders() -> Fallible<()> {
    use toxi_db::{Database, DbPool};

    let runner = Runner::load()?;
    if runner.handles(Verb::Seed) {
        return runner.dispatch(Verb::Seed);
    }

    let db_url = load_database_url()?;

    let db = DbPool::connect(&db_url).await?;

    let seeds_dir = runner.seeds.dir.as_path();

    if !seeds_dir.exists() {
        println!("No seeds directory found.");
        return Ok(());
    }

    let wanted = runner.seeds.extension.as_str();

    // Get all seed files
    let mut seed_files: Vec<_> = fs::read_dir(seeds_dir)?
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            entry
                .path()
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s == wanted)
                .unwrap_or(false)
        })
        .collect();

    // Sort by filename (timestamp)
    seed_files.sort_by_key(|entry| entry.file_name());

    if seed_files.is_empty() {
        println!("No seed files found.");
        return Ok(());
    }

    println!("Running {} seeders...\n", seed_files.len());

    for entry in seed_files {
        let path = entry.path();
        let filename = path.file_name().unwrap().to_string_lossy();

        println!("🌱 Seeding: {}", filename);

        let sql = fs::read_to_string(&path)?;

        if !sql.trim().is_empty() {
            for statement in split_sql_statements(&sql) {
                db.execute(&statement).await?;
            }
            println!("   ✅ Done");
        } else {
            println!("   ⚠️  Empty seeder");
        }
    }

    println!("\n✅ All seeders run successfully!");

    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::commands::sql_script::split_sql_statements;

    #[test]
    fn sql_split_ignores_comments() {
        let sql = r#"
            -- start
            INSERT INTO users (id) VALUES (1);
            -- another
            INSERT INTO users (id) VALUES (2);
        "#;

        let statements = split_sql_statements(sql);
        assert_eq!(statements.len(), 2);
        assert!(statements[0].contains("VALUES (1)"));
        assert!(statements[1].contains("VALUES (2)"));
    }
}
