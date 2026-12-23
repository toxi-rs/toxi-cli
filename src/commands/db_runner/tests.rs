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
    let err = parse("[migrations]\nrunner = \"diesel\"\n").unwrap_err();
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
