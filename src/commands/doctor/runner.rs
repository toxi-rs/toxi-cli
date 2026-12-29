//! The part of `toxi doctor` that reports on the configured migration runner.

use std::path::Path;

use super::{db_runner, Report};

/// How many files of the kind the project says it writes.
pub(super) fn count_files(report: &mut Report, root: &Path, what: &str, files: &db_runner::Files) {
    let path = root.join(&files.dir);
    if !path.is_dir() {
        return;
    }
    let count = std::fs::read_dir(&path)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|e| {
                    e.path()
                        .extension()
                        .is_some_and(|x| x == files.extension.as_str())
                })
                .count()
        })
        .unwrap_or(0);
    report.ok(what, format!("{count} .{} file(s)", files.extension));
}

fn on_path(program: &str) -> bool {
    if program.contains('/') || program.contains('\\') {
        return Path::new(program).is_file();
    }
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|dir| dir.join(program).is_file()))
        .unwrap_or(false)
}

/// What runs this project's migrations, and whether it is there.
pub(super) fn check_runner(report: &mut Report, runner: &db_runner::Runner) {
    for key in &runner.unknown_keys {
        report.warn(
            "toxi.toml",
            format!("{key} is not a key this CLI reads"),
            "check the spelling against docs/foreign-databases.md",
        );
    }

    if !runner.any_declared() {
        report.ok("runner", "toxi-db, built in");
        return;
    }
    match runner.tool {
        Some(t) if runner.detected => report.ok("runner", format!("{}, found in Cargo.toml", t.name())),
        Some(t) => report.ok("runner", format!("{}, set in toxi.toml", t.name())),
        None => report.ok("runner", "commands named in toxi.toml"),
    }

    for verb in db_runner::Verb::ALL {
        match runner.spec(verb) {
            Some(spec) => {
                let line = runner.display(spec);
                // sea-orm's preset is a shell line that opens with `cd`
                let program = match runner.tool {
                    Some(t) if t.preset(verb).as_ref() == Some(spec) => Some(t.program().to_string()),
                    _ => spec.program(),
                };
                match program {
                    Some(program) if !on_path(&program) => report.bad(
                        verb.label(),
                        format!("{line} ({program} is not on PATH)"),
                        format!("install it, or point {} at something that is", verb.key()),
                    ),
                    _ => report.ok(verb.label(), line),
                }
            }
            None if verb == db_runner::Verb::New => report.ok(verb.label(), "toxi writes the file"),
            None if runner.refusal(verb).is_some() && runner.tool.is_some() => report.warn(
                verb.label(),
                runner.refusal(verb).unwrap_or_default(),
                format!("`{}` will say so and stop", verb.command()),
            ),
            None if runner.handles(verb) => report.warn(
                verb.label(),
                "no command configured",
                format!("`{}` will say so and stop", verb.command()),
            ),
            None => report.ok(verb.label(), "toxi-db"),
        }
    }
}
