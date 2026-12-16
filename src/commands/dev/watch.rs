//! Deciding which filesystem events should trigger a rebuild.

use notify::{event::ModifyKind, Event};
use std::path::Path;

pub(super) fn should_reload(event: &Event, ignore_patterns: &[String]) -> bool {
    let is_relevant_event = matches!(
        event.kind,
        notify::EventKind::Modify(ModifyKind::Data(_))
            | notify::EventKind::Create(_)
            | notify::EventKind::Remove(_)
    );
    if !is_relevant_event {
        return false;
    }

    for path in &event.paths {
        let path_str = path.to_string_lossy();
        if should_ignore_path(&path_str, ignore_patterns) {
            continue;
        }

        if is_reloadable_path(path) {
            return true;
        }
    }

    false
}

pub(super) fn should_ignore_path(path: &str, ignore_patterns: &[String]) -> bool {
    if path.contains("/target/")
        || path.contains("\\target\\")
        || path.contains("/node_modules/")
        || path.contains("\\node_modules\\")
        || path.contains("/.git/")
        || path.contains("\\.git\\")
    {
        return true;
    }

    ignore_patterns
        .iter()
        .filter(|pattern| !pattern.is_empty())
        .any(|pattern| path.contains(pattern))
}

pub(super) fn is_reloadable_path(path: &Path) -> bool {
    if let Some(file_name) = path.file_name().and_then(|name| name.to_str()) {
        if matches!(
            file_name,
            "Cargo.toml" | "Cargo.lock" | "toxi.toml" | ".env"
        ) {
            return true;
        }
    }

    matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some(
            "rs" | "toml" | "html" | "css" | "js" | "sql" | "md" | "yaml" | "yml" | "json" | "env"
        )
    )
}

pub(super) fn default_ignore_patterns(extra: &[String]) -> Vec<String> {
    let mut patterns = vec![
        "/target/".to_string(),
        "\\target\\".to_string(),
        "/node_modules/".to_string(),
        "\\node_modules\\".to_string(),
        "/.git/".to_string(),
        "\\.git\\".to_string(),
    ];

    for pattern in extra {
        if !pattern.is_empty() && !patterns.contains(pattern) {
            patterns.push(pattern.clone());
        }
    }

    patterns
}
