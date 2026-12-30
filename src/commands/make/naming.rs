//! Name validation and the string munging the generators rely on.

use std::io;

pub(super) fn validate_rust_type_name(name: &str) -> Result<(), io::Error> {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "name cannot be empty",
        ));
    };

    if !(first.is_ascii_alphabetic() || first == '_') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "name must start with a letter or underscore",
        ));
    }

    if !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "name must contain only letters, numbers, and underscores",
        ));
    }

    Ok(())
}

pub(super) fn validate_route_name(name: &str) -> Result<(), io::Error> {
    if name.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "name cannot be empty",
        ));
    }

    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "route names may contain only letters, numbers, underscores, and hyphens",
        ));
    }

    Ok(())
}

pub(super) fn render_model_fields(fields: &[String]) -> Result<Vec<String>, io::Error> {
    fields
        .iter()
        .map(|field| {
            let (name, ty) = parse_field_definition(field)?;
            Ok(format!("    pub {name}: {ty},"))
        })
        .collect()
}

pub(super) fn parse_field_definition(field: &str) -> Result<(String, String), io::Error> {
    let mut parts = field.splitn(2, ':');
    let name = parts.next().unwrap_or_default().trim();
    let raw_type = parts.next().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("invalid field definition `{field}`; expected name:type"),
        )
    })?;

    if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') || name.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("invalid field name `{name}`"),
        ));
    }

    let raw = raw_type.trim().to_ascii_lowercase();
    let (optional, base) = match raw.strip_prefix("optional_") {
        Some(rest) => (true, rest),
        None => (false, raw.as_str()),
    };
    let base_type = match base {
        "string" | "text" => "String",
        "integer" | "int" | "bigint" => "i64",
        "float" | "double" | "decimal" => "f64",
        "boolean" | "bool" => "bool",
        "uuid" => "String",
        // toxi-db reads rows through sqlx's Any driver, which has no JSON
        // type, so JSON is kept as text.
        "json" => "String",
        "timestamp" | "datetime" => "i64",
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("unsupported field type `{raw}`"),
            ));
        }
    };
    let rust_type = if optional { format!("Option<{base_type}>") } else { base_type.to_string() };

    Ok((name.to_string(), rust_type))
}

pub(super) fn to_snake_case(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 4);
    for (i, ch) in input.chars().enumerate() {
        if ch.is_ascii_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch.to_ascii_lowercase());
        }
    }
    out
}

pub(super) fn pluralize_table_name(base: &str) -> String {
    if base.ends_with('s') {
        base.to_string()
    } else {
        format!("{base}s")
    }
}

pub(super) fn singularize_route_name(base: &str) -> String {
    if let Some(stripped) = base.strip_suffix('s') {
        stripped.to_string()
    } else {
        base.to_string()
    }
}
