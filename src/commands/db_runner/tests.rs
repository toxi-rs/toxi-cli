use super::*;

fn parse(toml_src: &str) -> Fallible<Runner> {
    fn get<T: Default + for<'de> Deserialize<'de>>(doc: &toml::Value, name: &str) -> T {
        match doc.get(name) {
            Some(v) => v.clone().try_into().unwrap(),
            None => T::default(),
        }
    }
    let doc: toml::Value = toml::from_str(toml_src).unwrap();
    Runner::assemble(get(&doc, "migrations"), get(&doc, "seeds"))
}

#[test]
fn no_configuration_is_toxi_db_in_the_usual_places() {
    let runner = parse("").unwrap();
    assert!(!runner.any_declared());
    assert_eq!(runner.migrations.dir, PathBuf::from("migrations"));
    assert_eq!(runner.migrations.extension, "sql");
    assert_eq!(runner.seeds.dir, PathBuf::from("seeds"));
    for verb in [Verb::Run, Verb::Revert, Verb::Status, Verb::Seed] {
        assert!(!runner.is_declared(verb));
        assert!(runner.refusal(verb).is_none());
    }
}

#[test]
fn a_declared_command_takes_over_only_that_verb() {
    let runner = parse("[migrations]\nrun = \"sqlx migrate run\"\n").unwrap();
    assert!(runner.is_declared(Verb::Run));
    assert!(!runner.is_declared(Verb::Revert));
    assert!(runner.refusal(Verb::Revert).is_none());
    assert_eq!(
        runner.spec(Verb::Run),
        Some(&Spec::Line("sqlx migrate run".into()))
    );
}

#[test]
fn forcing_the_runner_turns_a_missing_verb_into_a_refusal() {
    let runner = parse("[migrations]\nrunner = \"command\"\nrun = \"./m.sh\"\n").unwrap();
    assert!(runner.refusal(Verb::Run).is_none());
    let refusal = runner.refusal(Verb::Status).expect("status is unanswerable");
    assert!(refusal.contains("[migrations] status"));
}

#[test]
fn an_argv_list_stays_a_list() {
    let runner = parse("[seeds]\nrun = [\"cqlsh\", \"-f\", \"seeds/all.cql\"]\n").unwrap();
    assert_eq!(
        runner.spec(Verb::Seed),
        Some(&Spec::Argv(vec![
            "cqlsh".into(),
            "-f".into(),
            "seeds/all.cql".into()
        ]))
    );
}

#[test]
fn directories_and_extensions_are_the_projects_own() {
    let runner =
        parse("[migrations]\ndir = \"db/cql\"\nextension = \".cql\"\n[seeds]\ndir = \"db/seed\"\n")
            .unwrap();
    assert_eq!(runner.migrations.dir, PathBuf::from("db/cql"));
    assert_eq!(runner.migrations.extension, "cql");
    assert_eq!(runner.seeds.dir, PathBuf::from("db/seed"));
}

#[test]
fn toxi_db_plus_a_command_is_a_contradiction() {
    let err = parse("[migrations]\nrunner = \"toxi-db\"\nrun = \"x\"\n").unwrap_err();
    assert!(err.to_string().contains("Pick one"));
}

#[test]
fn an_unknown_runner_name_is_rejected() {
    let err = parse("[migrations]\nrunner = \"flyway\"\n").unwrap_err();
    assert!(err.to_string().contains("\"command\""));
}

#[test]
fn braces_carry_the_directory_into_the_command() {
    let runner = parse(
        "[migrations]\ndir = \"db/cql\"\nextension = \"cql\"\nrun = \"./m.sh {dir} {ext} {url}\"\n",
    )
    .unwrap();
    let spec = runner.spec(Verb::Run).unwrap();
    let rendered = runner.render(spec, Some("scylla://x")).unwrap();
    assert_eq!(rendered.printable(), "./m.sh db/cql cql scylla://x");
    assert_eq!(runner.display(spec), "./m.sh db/cql cql {url}");
}

#[test]
fn a_url_placeholder_with_no_url_is_an_error() {
    let runner = parse("[migrations]\nrun = \"./m.sh {url}\"\n").unwrap();
    let spec = runner.spec(Verb::Run).unwrap();
    assert!(runner.render(spec, None).is_err());
}

#[test]
fn misspelled_keys_are_collected_rather_than_swallowed() {
    let runner = parse("[migrations]\nrevrt = \"oops\"\n").unwrap();
    assert_eq!(runner.unknown_keys, vec!["[migrations] revrt"]);
}

fn with_manifest(toml_src: &str, manifest: &str) -> Fallible<Runner> {
    let doc: toml::Value = toml::from_str(toml_src).unwrap();
    let m = doc.get("migrations").map(|v| v.clone().try_into().unwrap()).unwrap_or_default();
    Runner::assemble_with(m, SeedsSection::default(), Some(manifest))
}

fn argv(spec: &Spec) -> String {
    spec.printable()
}

#[test]
fn a_tool_fills_every_verb() {
    let runner = parse("[migrations]\ntool = \"diesel\"\n").unwrap();
    assert_eq!(runner.tool, Some(Tool::Diesel));
    assert_eq!(argv(runner.spec(Verb::Run).unwrap()), "diesel migration run --migration-dir {dir}");
    assert_eq!(runner.display(runner.spec(Verb::Revert).unwrap()), "diesel migration revert --migration-dir migrations");
    assert!(runner.handles(Verb::Status));
    assert!(runner.is_declared(Verb::New));
    // seeds stay with toxi's own runner
    assert!(!runner.handles(Verb::Seed));
}

#[test]
fn every_tool_name_parses() {
    for (name, tool) in [
        ("diesel", Tool::Diesel),
        ("sea-orm", Tool::SeaOrm),
        ("seaorm", Tool::SeaOrm),
        ("sqlx", Tool::Sqlx),
        ("sqlx-cli", Tool::Sqlx),
        ("refinery", Tool::Refinery),
    ] {
        let runner = parse(&format!("[migrations]\ntool = \"{name}\"\n")).unwrap();
        assert_eq!(runner.tool, Some(tool), "{name}");
    }
    let err = parse("[migrations]\ntool = \"flyway\"\n").unwrap_err().to_string();
    assert!(err.contains("diesel") && err.contains("command"), "{err}");
}

#[test]
fn sea_orm_runs_inside_its_migration_crate() {
    let runner = parse("[migrations]\ntool = \"sea-orm\"\n").unwrap();
    assert_eq!(runner.migrations.dir, PathBuf::from("migration"));
    assert_eq!(
        runner.display(runner.spec(Verb::Run).unwrap()),
        "cd \"migration\" && cargo run --quiet -- up"
    );
    assert!(runner.display(runner.spec(Verb::New).unwrap()).ends_with("generate {name}"));
}

#[test]
fn sqlx_presets_use_the_source_dir() {
    let runner = parse("[migrations]\ntool = \"sqlx\"\ndir = \"db\"\n").unwrap();
    assert_eq!(runner.display(runner.spec(Verb::Status).unwrap()), "sqlx migrate info --source db");
    assert_eq!(argv(runner.spec(Verb::New).unwrap()), "sqlx migrate add -r --source {dir} {name}");
}

#[test]
fn refinery_says_what_it_cannot_do() {
    let runner = parse("[migrations]\ntool = \"refinery\"\n").unwrap();
    assert!(runner.is_declared(Verb::Run));
    assert!(runner.refusal(Verb::Revert).unwrap().contains("no down migrations"));
    assert!(runner.refusal(Verb::Status).unwrap().contains("refinery_schema_history"));
    assert!(!runner.is_declared(Verb::New));
}

#[test]
fn a_declared_verb_beats_the_preset() {
    let runner = parse("[migrations]\ntool = \"diesel\"\nrun = \"./migrate.sh\"\n").unwrap();
    assert_eq!(argv(runner.spec(Verb::Run).unwrap()), "./migrate.sh");
    assert!(argv(runner.spec(Verb::Revert).unwrap()).starts_with("diesel"));
}

#[test]
fn cargo_toml_decides_when_toxi_toml_does_not() {
    let diesel = "[dependencies]\ntoxi = \"4\"\ndiesel = \"2\"\n";
    let r = with_manifest("", diesel).unwrap();
    assert_eq!(r.tool, Some(Tool::Diesel));
    assert!(r.detected);

    let sea = "[dependencies]\nsea-orm = \"1\"\n";
    assert_eq!(with_manifest("", sea).unwrap().tool, Some(Tool::SeaOrm));

    // sqlx next to toxi-db is toxi-db's
    let with_db = "[dependencies]\ntoxi = \"4\"\nsqlx = \"0.8\"\n";
    assert_eq!(with_manifest("", with_db).unwrap().tool, None);
    let bare = "[dependencies]\ntoxi = { version = \"4\", default-features = false }\nsqlx = \"0.8\"\n";
    assert_eq!(with_manifest("", bare).unwrap().tool, Some(Tool::Sqlx));
    let db_feature = "[dependencies]\ntoxi = { version = \"4\", default-features = false, features = [\"database\"] }\nsqlx = \"0.8\"\n";
    assert_eq!(with_manifest("", db_feature).unwrap().tool, None);

    // toxi.toml has the last word
    let pinned = with_manifest("[migrations]\ntool = \"toxi-db\"\n", diesel).unwrap();
    assert_eq!(pinned.tool, None);
    assert!(!pinned.handles(Verb::Run));
}

#[test]
fn tool_and_runner_must_agree() {
    assert!(parse("[migrations]\ntool = \"sqlx\"\nrunner = \"diesel\"\n").is_err());
    assert!(parse("[migrations]\ntool = \"sqlx\"\nrunner = \"sqlx\"\n").is_ok());
}

#[test]
fn a_missing_tool_names_the_install_command() {
    let runner = parse("[migrations]\nrun = [\"definitely-not-a-real-binary-xyz\", \"up\"]\n").unwrap();
    let err = runner.dispatch(Verb::Run).unwrap_err().to_string();
    assert!(err.contains("definitely-not-a-real-binary-xyz") && err.contains("PATH"), "{err}");

    let mut runner = parse("[migrations]\ntool = \"refinery\"\n").unwrap();
    runner.declared.insert(
        Verb::Run.key(),
        Spec::Argv(vec!["refinery-missing-xyz".into()]),
    );
    let err = runner.dispatch(Verb::Run).unwrap_err().to_string();
    assert!(err.contains("refinery-missing-xyz"), "{err}");
}

#[test]
fn refinery_numbers_new_files() {
    let dir = tempfile::tempdir().unwrap();
    let a = refinery_new(dir.path(), "create_users").unwrap();
    let b = refinery_new(dir.path(), "Add_Index").unwrap();
    assert_eq!(a.file_name().unwrap(), "V1__create_users.sql");
    assert_eq!(b.file_name().unwrap(), "V2__add_index.sql");
}

#[test]
fn a_relative_sqlite_url_is_anchored_at_the_project() {
    use super::tools::absolute_sqlite;
    let root = std::path::Path::new("/srv/app");
    assert_eq!(absolute_sqlite("sqlite://./data.db?mode=rwc", root), "sqlite:///srv/app/data.db?mode=rwc");
    assert_eq!(absolute_sqlite("sqlite:data.db", root), "sqlite:///srv/app/data.db");
    assert_eq!(absolute_sqlite("sqlite:///var/x.db", root), "sqlite:///var/x.db");
    assert_eq!(absolute_sqlite("sqlite::memory:", root), "sqlite::memory:");
    assert_eq!(absolute_sqlite("postgres://h/db", root), "postgres://h/db");
}
