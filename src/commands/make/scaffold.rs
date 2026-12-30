//! Writing generated files and wiring them into the project's module tree.

use std::fs;
use std::io;
use std::path::Path;

pub(super) fn write_generated_source(
    kind: &str,
    root_module: &str,
    file_stem: &str,
    contents: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let module_dir = Path::new("src").join(root_module);
    fs::create_dir_all(&module_dir)?;

    let file_path = module_dir.join(format!("{file_stem}.rs"));
    ensure_file_does_not_exist(&file_path)?;

    ensure_root_module_declaration(root_module)?;
    ensure_module_export(&module_dir.join("mod.rs"), file_stem)?;

    fs::write(&file_path, contents)?;
    println!("✅ {kind} created: {}", file_path.display());
    Ok(())
}

pub(super) fn write_generated_route(
    file_stem: &str,
    contents: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let module_dir = Path::new("src/routes");
    fs::create_dir_all(module_dir)?;

    let file_path = module_dir.join(format!("{file_stem}.rs"));
    ensure_file_does_not_exist(&file_path)?;

    ensure_root_module_declaration("routes")?;
    ensure_route_registry(&module_dir.join("mod.rs"), file_stem)?;

    fs::write(&file_path, contents)?;
    println!("✅ Route created: {}", file_path.display());
    Ok(())
}

fn ensure_file_does_not_exist(path: &Path) -> Result<(), io::Error> {
    if path.exists() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("file already exists: {}", path.display()),
        ));
    }

    Ok(())
}

fn ensure_root_module_declaration(module_name: &str) -> Result<(), io::Error> {
    for path in [Path::new("src/main.rs"), Path::new("src/lib.rs")] {
        if !path.exists() {
            continue;
        }

        let content = fs::read_to_string(path)?;
        let declaration = if path.ends_with("lib.rs") {
            format!("pub mod {module_name};")
        } else {
            format!("mod {module_name};")
        };
        let updated = insert_module_declaration(&content, &declaration);
        if updated != content {
            fs::write(path, updated)?;
        }
    }

    Ok(())
}

pub(super) fn insert_module_declaration(content: &str, declaration: &str) -> String {
    if content.contains(declaration) || content.contains(&format!("pub {declaration}")) {
        return content.to_string();
    }

    let mut insert_at = 0usize;
    let mut cursor = 0usize;

    for line in content.split_inclusive('\n') {
        // Top level only: an indented `use` sits inside a function.
        if line.starts_with("use ")
            || line.starts_with("mod ")
            || line.starts_with("pub mod ")
        {
            insert_at = cursor + line.len();
        }
        cursor += line.len();
    }

    let mut updated = String::with_capacity(content.len() + declaration.len() + 1);
    updated.push_str(&content[..insert_at]);
    if insert_at > 0 && !updated.ends_with('\n') {
        updated.push('\n');
    }
    updated.push_str(declaration);
    updated.push('\n');
    updated.push_str(&content[insert_at..]);
    updated
}

fn ensure_module_export(path: &Path, module_name: &str) -> Result<(), io::Error> {
    let declaration = format!("pub mod {module_name};");
    let mut content = if path.exists() {
        fs::read_to_string(path)?
    } else {
        String::from("// Generated modules in this directory are exported here.\n")
    };

    if content.contains(&declaration) {
        return Ok(());
    }

    if !content.ends_with('\n') && !content.is_empty() {
        content.push('\n');
    }
    content.push_str(&declaration);
    content.push('\n');

    fs::write(path, content)
}

fn ensure_route_registry(path: &Path, module_name: &str) -> Result<(), io::Error> {
    let mut content = if path.exists() {
        fs::read_to_string(path)?
    } else {
        route_registry_template()
    };

    content = insert_module_declaration(&content, &format!("pub mod {module_name};"));

    if content.contains("pub fn register(_router: &mut Router)") {
        content = content.replacen(
            "pub fn register(_router: &mut Router)",
            "pub fn register(router: &mut Router)",
            1,
        );
    }

    if !content.contains("pub fn register(router: &mut Router)") {
        if !content.ends_with('\n') {
            content.push('\n');
        }
        content.push_str(
            "\npub fn register(router: &mut Router) {\n    register_generated(router);\n}\n",
        );
    }

    if !content.contains("fn register_generated(router: &mut Router)") {
        if !content.ends_with('\n') {
            content.push('\n');
        }
        content.push_str(
            "\nfn register_generated(router: &mut Router) {\n    // Generated route modules are registered here.\n}\n",
        );
    }

    ensure_line_in_function(
        &mut content,
        "pub fn register(router: &mut Router)",
        "    register_generated(router);",
    )?;
    ensure_line_in_function(
        &mut content,
        "fn register_generated(router: &mut Router)",
        &format!("    {module_name}::register(router);"),
    )?;

    fs::write(path, content)
}

fn route_registry_template() -> String {
    String::from(
        r#"use toxi::prelude::*;

pub fn register(router: &mut Router) {
    register_generated(router);
}

fn register_generated(router: &mut Router) {
    // Generated route modules are registered here.
}
"#,
    )
}

fn ensure_line_in_function(
    content: &mut String,
    signature: &str,
    line: &str,
) -> Result<(), io::Error> {
    let Some(signature_start) = content.find(signature) else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("could not find function signature `{signature}`"),
        ));
    };

    let open_brace = content[signature_start..]
        .find('{')
        .map(|offset| signature_start + offset)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("could not find function body for `{signature}`"),
            )
        })?;
    let close_brace = find_matching_brace(content, open_brace)?;

    if content[open_brace + 1..close_brace].contains(line.trim()) {
        return Ok(());
    }

    let mut insertion = String::new();
    if !content[..close_brace].ends_with('\n') {
        insertion.push('\n');
    }
    insertion.push_str(line);
    insertion.push('\n');
    content.insert_str(close_brace, &insertion);
    Ok(())
}

pub(super) fn find_matching_brace(content: &str, open_brace: usize) -> Result<usize, io::Error> {
    let bytes = content.as_bytes();
    let mut depth = 0usize;

    for (idx, byte) in bytes.iter().enumerate().skip(open_brace) {
        match byte {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Ok(idx);
                }
            }
            _ => {}
        }
    }

    Err(io::Error::new(
        io::ErrorKind::InvalidData,
        "could not find closing brace",
    ))
}
