//! Unit tests for the name munging and module-wiring helpers.

use super::naming::{
    parse_field_definition, pluralize_table_name, singularize_route_name, to_snake_case,
    validate_route_name, validate_rust_type_name,
};
use super::scaffold::{find_matching_brace, insert_module_declaration};

#[test]
fn snake_case_conversion() {
    assert_eq!(to_snake_case("UserProfile"), "user_profile");
    assert_eq!(to_snake_case("user"), "user");
}

#[test]
fn pluralize_table_names() {
    assert_eq!(pluralize_table_name("users"), "users");
    assert_eq!(pluralize_table_name("post"), "posts");
}

#[test]
fn validates_type_names() {
    assert!(validate_rust_type_name("User").is_ok());
    assert!(validate_rust_type_name("_User1").is_ok());
    assert!(validate_rust_type_name("1User").is_err());
    assert!(validate_rust_type_name("user-name").is_err());
}

#[test]
fn validates_route_names() {
    assert!(validate_route_name("users").is_ok());
    assert!(validate_route_name("admin-users").is_ok());
    assert!(validate_route_name("users/posts").is_err());
}

#[test]
fn parses_model_fields() {
    assert_eq!(
        parse_field_definition("email:string").unwrap(),
        ("email".to_string(), "String".to_string())
    );
    assert_eq!(
        parse_field_definition("age:integer").unwrap(),
        ("age".to_string(), "i64".to_string())
    );
    assert!(parse_field_definition("broken").is_err());
}

#[test]
fn singularizes_route_names() {
    assert_eq!(singularize_route_name("users"), "user");
    assert_eq!(singularize_route_name("news"), "new");
    assert_eq!(singularize_route_name("post"), "post");
}

#[test]
fn inserts_missing_module_declarations_once() {
    let content = "use toxi::prelude::*;\n\nmod routes;\n";
    let updated = insert_module_declaration(content, "mod services;");
    assert!(updated.contains("mod services;"));

    let second = insert_module_declaration(&updated, "mod services;");
    assert_eq!(updated, second);
}

#[test]
fn does_not_duplicate_pub_module_declarations() {
    let content = "pub mod routes;\n";
    let updated = insert_module_declaration(content, "pub mod routes;");
    assert_eq!(content, updated);
}

#[test]
fn matches_function_braces() {
    let source = "pub fn register(router: &mut Router) {\n    register_generated(router);\n}\n";
    let open = source.find('{').unwrap();
    let close = find_matching_brace(source, open).unwrap();
    assert_eq!(&source[close..=close], "}");
}

#[test]
fn module_lines_go_at_the_top_level_not_inside_a_function() {
    let content = "mod schema;\n\nuse a::b;\n\nfn f() {\n    use c::d;\n}\n";
    let updated = insert_module_declaration(content, "mod models;");
    assert!(updated.contains("use a::b;\nmod models;\n"), "{updated}");
}

#[test]
fn sqlx_is_added_once_for_the_from_row_derive() {
    use super::generators::add_sqlx_dependency;
    let manifest = "[package]\nname = \"a\"\n\n[dependencies]\ntoxi = \"4\"\n";
    let out = add_sqlx_dependency(manifest).unwrap();
    assert!(out.contains("[dependencies]\nsqlx = { version = \"0.8\""), "{out}");
    assert!(add_sqlx_dependency(&out).is_none());
}
