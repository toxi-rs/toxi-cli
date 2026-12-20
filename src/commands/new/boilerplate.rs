//! Module barrels, routes and static assets for fullstack/API projects.

use super::microservice::create_microservice_boilerplate;
use super::serverless::create_serverless_boilerplate;
use super::ProjectType;
use std::fs;
use std::path::Path;

// Embed the Toxi SVG logo at compile time so `toxi new` can write it
// to the generated project's `public/images/` directory.
const TOXI_LOGO_SVG: &str = include_str!("../../templates/toxi.svg");

pub(super) fn create_boilerplate(path: &Path, name: &str, p_type: ProjectType) -> std::io::Result<()> {
    // Bare scaffolds nothing. main.rs holds the routes and the layout is
    // the user's to invent.
    if matches!(p_type, ProjectType::Bare) {
        return Ok(());
    }

    if matches!(p_type, ProjectType::Serverless) {
        return create_serverless_boilerplate(path, name);
    }

    if matches!(p_type, ProjectType::Microservice) {
        return create_microservice_boilerplate(path, name);
    }

    // Standard non-serverless: module barrels, routes, assets.
    let module_files: &[(&str, &str)] = &[
        ("src/models/mod.rs",
         "// Data models and ORM structs are defined here.\n\
          // Use `toxi make model User name:string email:string` to scaffold.\n"),
        ("src/controllers/mod.rs",
         "// Controllers handle HTTP requests and return responses.\n\
          // Use `toxi make controller Auth` to scaffold.\n"),
        ("src/services/mod.rs",
         "// Services contain business logic, keeping controllers thin.\n\
          // Use `toxi make service Payment` to scaffold.\n"),
        ("src/middleware/mod.rs",
         "// Middleware runs before/after request handlers.\n\
          // Use `toxi make middleware RequireAuth` to scaffold.\n"),
        ("src/validators/mod.rs",
         "// Validators check and sanitize user input.\n\
          // Use `toxi make validator CreateUser` to scaffold.\n"),
        ("src/jobs/mod.rs",
         "// Background jobs for async processing (emails, reports, etc.).\n\
          // Use `toxi make job SendWelcomeEmail` to scaffold.\n"),
        ("src/policies/mod.rs",
         "// Authorization policies control access to resources.\n\
          // Use `toxi make policy PostPolicy` to scaffold.\n"),
        ("src/events/mod.rs",
         "// Event handlers react to domain events.\n\
          // Use `toxi make event UserRegistered` to scaffold.\n"),
    ];

    for (file_path, content) in module_files {
        fs::write(path.join(file_path), content)?;
    }

    // Routes, register all HTTP handlers here.
    let routes_content = match p_type {
        ProjectType::Fullstack => {
            r#"// Route registration.
//
// Add your routes inside `register()`. The `register_generated()` function
// is where `toxi make route` inserts new route bindings automatically.
//
// Template rendering:
//   This scaffold registers a TemplateContext as shared state so that
//   every handler can render templates without creating the engine
//   from scratch. See the `index` handler below.
//
//   If you prefer the manual per-request approach (no state), just
//   drop the `router.with_state(...)` call and create a TemplateEngine
//   directly inside each handler, both patterns work.

use toxi::prelude::*;
use toxi::template::{Context, TemplateContext};
use std::sync::Arc;

/// Register all application routes on the router.
pub fn register(router: &mut Router) {
    // Share template directory config via type-safe State extractor.
    // The engine is created per-call, zero global lifecycle coupling.
    let templates = Arc::new(TemplateContext::new("templates"));
    router.with_state(templates);

    router.get("/", index);
    register_generated(router);
}

fn register_generated(router: &mut Router) {
    let _ = router;
}

async fn index(templates: State<Arc<TemplateContext>>) -> Result<Response> {
    let mut context = Context::new();
    context.set("name", "Toxi");

    // State is a tuple struct, deref with `.0` to access the inner TemplateContext
    let body = templates.0
        .render("index.html", &context)
        .map_err(|e| Error::InternalServerError(e.to_string()))?;

    Ok(Response::html(body))
}
"#
        }
        ProjectType::Api => {
            r#"// Route registration.

use toxi::prelude::*;

pub fn register(router: &mut Router) {
    router.get("/api/health", health);
    register_generated(router);
}

fn register_generated(router: &mut Router) {
    let _ = router;
}

async fn health(_req: Request) -> Result<Response> {
    Ok(Response::json_val(json!({"status": "ok"})))
}
"#
        }
        _ => {
            r#"// Route registration.

use toxi::prelude::*;

pub fn register(router: &mut Router) {
    register_generated(router);
}

fn register_generated(router: &mut Router) {
    let _ = router;
}
"#
        }
    };
    fs::write(path.join("src/routes/mod.rs"), routes_content)?;

    // Fullstack-specific: static assets, logo, and HTML template.
    if let ProjectType::Fullstack = p_type {
        // ---- CSS (with comments for beginners) ----
        let css_content = r#"/* Toxi default styles.
 *
 * These styles create a simple centred card layout for the welcome page.
 * Replace or extend them to match your design.
 */

body {
    /* System font stack for fast, native-looking text. */
    font-family: system-ui, -apple-system, Segoe UI, Roboto, sans-serif;

    /* Centre the card both horizontally and vertically. */
    display: flex;
    justify-content: center;
    align-items: center;
    min-height: 100vh;
    margin: 0;

    /* Dark background. */
    background-color: #0f172a;
    color: #e2e8f0;
}

.container {
    text-align: center;
    padding: 40px;
    background-color: #1e293b;
    border-radius: 12px;
}

/* Logo sizing, adjust width/height to taste. */
.logo {
    width: 200px;
    height: auto;
    margin-bottom: 24px;
}

h1 {
    margin: 0 0 8px;
    font-size: 2rem;
}

p {
    margin: 0;
    opacity: 0.8;
}
"#;
        fs::write(path.join("public/css/style.css"), css_content)?;

        // ---- JS placeholder ----
        let js_content = r#"// Client-side JavaScript.
// This file is served at /js/app.js from the public/ directory.
console.log('Toxi app loaded');
"#;
        fs::write(path.join("public/js/app.js"), js_content)?;

        // ---- Toxi SVG logo ----
        // Written as a static file in public/images/.
        // Referenced in HTML as <img src="/images/toxi.svg">.
        // Developers can delete or replace this file freely.
        fs::write(path.join("public/images/toxi.svg"), TOXI_LOGO_SVG)?;

        // ---- HTML welcome template ----
        // Uses Handlebars-style {{ variable }} placeholders.
        // The logo and favicon both reference files in public/.
        let template_content = r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Hello, Toxi</title>

  <!-- Favicon, the Toxi logo from public/images/.
       Delete this line or point it to your own icon. -->
  <link rel="icon" type="image/svg+xml" href="/images/toxi.svg">

  <!-- Styles from public/css/style.css -->
  <link rel="stylesheet" href="/css/style.css">
</head>
<body>
  <div class="container">
    <!-- Logo, served from public/images/toxi.svg.
         Remove this <img> or replace the src with your own logo. -->
    <img class="logo" src="/images/toxi.svg" alt="Toxi logo">

    <h1>Hello, {{ name }}!</h1>
    <p>Your Toxi app is running. Start building something great.</p>
  </div>

  <!-- Client-side JS from public/js/app.js -->
  <script src="/js/app.js"></script>
</body>
</html>
"#;
        fs::write(path.join("templates/index.html"), template_content)?;
    }

    Ok(())
}
