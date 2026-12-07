// src/generators/middleware.rs — Middleware generator.

use crate::generators::{is_rullst_project, is_valid_rust_identifier, middleware_to_snake_case};
use colored::*;
use std::fs;
use std::path::Path;

pub fn create_new_middleware(name: &str) -> Result<(), Box<dyn std::error::Error>> {
    validate_project_root()?;

    let snake_name = middleware_to_snake_case(name);
    validate_middleware_identifier(name, &snake_name)?;

    println!(
        "{}",
        format!("🛠️ Generating Rullst middleware: {}...", snake_name)
            .cyan()
            .bold()
    );

    let middlewares_dir = Path::new("src/middlewares");
    if !middlewares_dir.exists() {
        fs::create_dir_all(middlewares_dir)?;
    }

    register_middleware_in_mod(middlewares_dir, &snake_name)?;
    create_middleware_file(middlewares_dir, &snake_name)?;
    inject_middleware_module_in_main()?;

    println!(
        "{}",
        format!(
            "✨ Middleware '{}' successfully created at '{}/{}.rs'!",
            snake_name,
            middlewares_dir.display(),
            snake_name
        )
        .green()
        .bold()
    );
    println!("{}", "How to map in your routes using Axum layers:".cyan());
    println!("{}", "  1. Use: 'use rullst::middleware::from_fn;'".cyan());
    println!(
        "{}",
        format!(
            "  2. Use: 'use crate::middlewares::{}::{};'",
            snake_name, snake_name
        )
        .cyan()
    );
    println!(
        "{}",
        format!(
            "  3. Add: '.layer(from_fn({}))' on your router.",
            snake_name
        )
        .cyan()
    );

    Ok(())
}

/// Rejects a name whose module and function would not be a non-keyword Rust
/// identifier (for example `Bad.Name`) before `src/middlewares/mod.rs` is edited.
fn validate_middleware_identifier(name: &str, snake_name: &str) -> std::io::Result<()> {
    if !name.trim().is_empty() && is_valid_rust_identifier(snake_name) {
        return Ok(());
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        format!(
            "middleware name must produce a valid non-keyword Rust identifier (`{snake_name}`); use letters, digits, `_` or `-`, for example RequestAudit"
        ),
    ))
}

fn validate_project_root() -> Result<(), Box<dyn std::error::Error>> {
    if !is_rullst_project() {
        return Err(crate::ui::error_report::ProjectRequired.into());
    }
    Ok(())
}

fn register_middleware_in_mod(
    middlewares_dir: &Path,
    snake_name: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let mod_path = middlewares_dir.join("mod.rs");
    if !mod_path.exists() {
        fs::write(&mod_path, "")?;
    }

    let mut mod_content = fs::read_to_string(&mod_path)?;
    let mod_declaration = format!("pub mod {};", snake_name);
    if !mod_content.contains(&mod_declaration) {
        if !mod_content.is_empty() && !mod_content.ends_with('\n') {
            mod_content.push('\n');
        }
        mod_content.push_str(&mod_declaration);
        mod_content.push('\n');
        fs::write(&mod_path, mod_content)?;
    }
    Ok(())
}

fn create_middleware_file(
    middlewares_dir: &Path,
    snake_name: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let middleware_path = middlewares_dir.join(format!("{}.rs", snake_name));
    if middleware_path.exists() {
        println!(
            "{}",
            format!(
                "⚠️ Warning: Middleware '{}.rs' already exists. Skipping file creation.",
                snake_name
            )
            .yellow()
        );
    } else {
        let template = render_middleware_source(&snake_name);
        fs::write(&middleware_path, template)?;
    }
    Ok(())
}

/// Renders the middleware module emitted by `make:middleware`.
fn render_middleware_source(snake_name: &str) -> String {
    format!(
        r#"use rullst::extract::Request;
use rullst::middleware::Next;
use rullst::response::Response;

pub async fn {snake_name}(req: Request, next: Next) -> Response {{
    // Pre-request logic here

    let response = next.run(req).await;

    // Post-request logic here

    response
}}
"#
    )
}

fn inject_middleware_module_in_main() -> Result<(), Box<dyn std::error::Error>> {
    let main_path = Path::new("src/main.rs");
    if main_path.exists() {
        let mut main_content = fs::read_to_string(main_path)?;
        if !main_content.contains("pub mod middlewares;")
            && !main_content.contains("mod middlewares;")
        {
            if main_content.contains("pub mod controllers;") {
                main_content = main_content.replace(
                    "pub mod controllers;",
                    "pub mod controllers;\npub mod middlewares;",
                );
            } else if main_content.contains("pub mod models;") {
                main_content = main_content
                    .replace("pub mod models;", "pub mod models;\npub mod middlewares;");
            } else {
                main_content = format!("pub mod middlewares;\n{}", main_content);
            }
            fs::write(main_path, main_content)?;
            println!(
                "{}",
                "ℹ️ Added 'pub mod middlewares;' to src/main.rs.".cyan()
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn middleware_names_must_produce_rust_identifiers() {
        let check =
            |name: &str| validate_middleware_identifier(name, &middleware_to_snake_case(name));
        for valid in ["RequestAudit", "rate-limit", "AuthMiddleware"] {
            assert!(check(valid).is_ok(), "{valid} must be accepted");
        }
        for invalid in ["Bad.Name", "../escape", "a/b", "9Lives", " "] {
            assert!(check(invalid).is_err(), "{invalid} must be rejected");
        }
    }

    #[test]
    fn generated_middleware_uses_canonical_boundary_imports() {
        let source = render_middleware_source("request_audit");
        assert!(source.contains("use rullst::extract::Request;"), "{source}");
        assert!(source.contains("use rullst::middleware::Next;"), "{source}");
        assert!(
            source.contains("use rullst::response::Response;"),
            "{source}"
        );
        syn::parse_file(&source).expect("generated middleware should parse");
    }
}
