// src/generators/migration.rs — Migration generator.
#![cfg_attr(mutants, mutants::skip)]

use crate::generators::{
    ProjectOrmBackend, introspect::validate_database_identifier, is_rullst_project,
    project_orm_backend,
};
use colored::*;
use std::fs;
use std::path::Path;

/// Where a project keeps its migrations.
const MIGRATIONS: &str = "src/migrations";

pub fn create_new_migration(name: &str) -> Result<(), Box<dyn std::error::Error>> {
    if !is_rullst_project() {
        return Err(crate::ui::error_report::ProjectRequired.into());
    }

    let snake_name = migration_snake_name(name)?;
    let timestamp = crate::clock::local_migration_stamp()?;
    let file_stem = format!("m{}_{}", timestamp, snake_name);

    println!(
        "{}",
        format!("🛠️ Generating Rullst migration: {}...", file_stem)
            .cyan()
            .bold()
    );

    let migrations_dir = Path::new("src/migrations");
    if !migrations_dir.exists() {
        fs::create_dir_all(migrations_dir)?;
    }

    let migration_path = migrations_dir.join(format!("{}.rs", file_stem));
    let table_name = get_table_name_from_migration(&snake_name);

    let template = render_migration(&file_stem, &table_name, project_orm_backend());

    fs::write(&migration_path, template)?;
    println!(
        "{}",
        format!(
            "✨ Rust migration successfully created at '{}'!",
            migration_path.display()
        )
        .green()
        .bold()
    );

    regenerate_migrations_mod()?;

    Ok(())
}

/// Normalizes a migration name without dropping any of its characters and
/// rejects names that cannot form the `m<timestamp>_<name>` module identifier.
fn migration_snake_name(name: &str) -> Result<String, std::io::Error> {
    let snake_name = name.to_lowercase().replace('-', "_");
    if is_migration_module_suffix(&snake_name) {
        Ok(snake_name)
    } else {
        Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!(
                "migration name '{name}' must contain only ASCII letters, digits, '_' or '-' (for example add_index_v2)"
            ),
        ))
    }
}

fn is_migration_module_suffix(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

/// Whether a `src/migrations` file stem can be declared as `pub mod <stem>;`.
fn is_migration_module_name(stem: &str) -> bool {
    stem.bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        && crate::generators::is_valid_rust_identifier(stem)
}

pub(crate) fn render_migration(
    file_stem: &str,
    table_name: &str,
    backend: ProjectOrmBackend,
) -> String {
    match backend {
        ProjectOrmBackend::Sqlx => render_sqlx_migration(file_stem, table_name),
        ProjectOrmBackend::Turso => render_turso_migration(file_stem, table_name),
    }
}

fn render_sqlx_migration(file_stem: &str, table_name: &str) -> String {
    format!(
        r#"use rullst::db::schema::{{Schema, Migration}};
use rullst::db::async_trait;

pub struct MigrationImpl;

#[async_trait]
impl Migration for MigrationImpl {{
    fn name(&self) -> &'static str {{
        "{file_stem}"
    }}

    async fn up(&self) -> Result<(), rullst::orm::Error> {{
        Schema::create("{table_name}", |table| {{
            table.id();
            // Add your fields here (e.g. table.string("title");)
            table.timestamps();
        }})
        .await
    }}

    async fn down(&self) -> Result<(), rullst::orm::Error> {{
        Schema::drop_if_exists("{table_name}").await
    }}
}}
"#,
        file_stem = file_stem,
        table_name = table_name
    )
}

fn render_turso_migration(file_stem: &str, table_name: &str) -> String {
    format!(
        r#"use rullst_orm::polyglot::{{
    PolyglotError, TursoMigration, TursoStatement,
}};

pub fn migration() -> Result<TursoMigration, PolyglotError> {{
    TursoMigration::new(
        "{file_stem}",
        vec![TursoStatement::new(
            "CREATE TABLE {table_name} (id INTEGER PRIMARY KEY AUTOINCREMENT)",
            vec![],
        )?],
    )?
    .with_down(vec![TursoStatement::new(
        "DROP TABLE {table_name}",
        vec![],
    )?])
}}
"#
    )
}

fn get_table_name_from_migration(name: &str) -> String {
    let s = name.to_lowercase();
    if let Some(stripped) = s.strip_prefix("create_") {
        if let Some(inner) = stripped.strip_suffix("_table") {
            inner.to_string()
        } else {
            stripped.to_string()
        }
    } else {
        "table_name".to_string()
    }
}

/// Registers every migration file of `src/migrations` in its `mod.rs`.
pub fn regenerate_migrations_mod() -> Result<(), Box<dyn std::error::Error>> {
    let migrations_dir = Path::new("src/migrations");
    if !migrations_dir.exists() {
        return Ok(());
    }
    let (path, existing, updated) =
        planned_migrations_mod(migrations_dir, None, project_orm_backend())?;
    if existing.as_deref() != Some(updated.as_str()) {
        fs::write(path, updated)?;
    }
    Ok(())
}

/// Refuses a `src/migrations` that the generators cannot read (a `mod.rs`
/// with a syntax error, a file name that is no module name) before a command
/// that writes a migration writes anything.
pub(crate) fn require_readable() -> Result<(), Box<dyn std::error::Error>> {
    migration_files(Path::new(MIGRATIONS))?;
    index::parse(migrations_index()?.trim_start_matches('\u{feff}'))?;
    Ok(())
}

/// Says what is left to do in `src/migrations/mod.rs` after a command that
/// wrote a migration (`before` has the earlier [`migration_files`]), where it
/// is the project's own code. An error when the new migration does not run.
pub(crate) fn require_registered(before: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    // A file name that cannot be a module is an error of the commands that
    // write migrations, not of the others.
    let modules = migration_files(Path::new(MIGRATIONS)).unwrap_or_default();
    let mut added = modules.clone();
    added.retain(|module| !before.contains(module));
    if added.is_empty() {
        return Ok(());
    }
    let source = migrations_index()?;
    match index::steps(&source, &modules, &added, project_orm_backend()) {
        Some(steps) if steps.required => Err(report(
            "The new migration is not registered",
            "The command wrote its files, but src/migrations/mod.rs is the project's own code there, so it was left unchanged and the new migration does not run yet.",
            &format!(
                "Do not run the command again; change src/migrations/mod.rs, in this order:\n{}",
                steps.text
            ),
        )),
        Some(steps) => {
            println!(
                "{}",
                format!("⚠️ Check src/migrations/mod.rs:\n{}", steps.text).yellow()
            );
            Ok(())
        }
        None => Ok(()),
    }
}

/// `src/migrations/mod.rs`, empty when it is missing.
fn migrations_index() -> std::io::Result<String> {
    match fs::read_to_string(Path::new(MIGRATIONS).join("mod.rs")) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        read => read,
    }
}

/// Whether `m….rs` is a migration: `m` and a digit, as the generators name
/// one, or the item that `get_migrations()` uses. Another name is a helper.
fn is_migration(stem: &str, path: &Path) -> bool {
    stem.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
        || fs::read_to_string(path).is_ok_and(|source| has_migration_item(&source))
}

/// Whether the source has a public `MigrationImpl` or `fn migration`, also one
/// from a macro. A comment or a private import that names it is not one.
fn has_migration_item(source: &str) -> bool {
    use syn::{Item, Visibility};

    // Listed, so the build points at the file that does not parse.
    let Ok(file) = syn::parse_file(source) else {
        return source.contains("MigrationImpl") || source.contains("pub fn migration(");
    };
    let public = |visibility: &Visibility| !matches!(visibility, Visibility::Inherited);
    let names_it = |tokens: String| {
        tokens
            .split(|character: char| !character.is_alphanumeric() && character != '_')
            .any(|word| word == "MigrationImpl")
    };
    file.items.iter().any(|item| match item {
        Item::Struct(item) => public(&item.vis) && item.ident == "MigrationImpl",
        Item::Enum(item) => public(&item.vis) && item.ident == "MigrationImpl",
        Item::Type(item) => public(&item.vis) && item.ident == "MigrationImpl",
        Item::Fn(item) => public(&item.vis) && item.sig.ident == "migration",
        Item::Use(item) => {
            public(&item.vis) && names_it(quote::ToTokens::to_token_stream(&item.tree).to_string())
        }
        Item::Macro(item) => names_it(item.mac.tokens.to_string()),
        _ => false,
    })
}

/// The migration files of `migrations_dir` as sorted module names; none when
/// the directory is missing.
pub(crate) fn migration_files(
    migrations_dir: &Path,
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let mut modules = Vec::new();
    let paths = match fs::read_dir(migrations_dir) {
        Ok(paths) => Some(paths),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    for path in paths.into_iter().flatten() {
        let path = path?.path();
        // A migration kept as `m<timestamp>_<name>/mod.rs`.
        if path.join("mod.rs").is_file()
            && let Some(name) = path.file_name().and_then(|name| name.to_str())
            && name.starts_with('m')
            && name.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
            && is_migration_module_name(name)
        {
            modules.push(name.to_owned());
        } else if let Some(ext) = path.extension()
            && ext == "rs"
            && let Some(stem) = path.file_stem()
        {
            let stem_str = stem.to_string_lossy().to_string();
            if stem_str != "mod" && stem_str.starts_with('m') && is_migration(&stem_str, &path) {
                // A stem such as `m..._add_index.v2` would make mod.rs unparsable.
                if !is_migration_module_name(&stem_str) {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        format!(
                            "'{}' is not a valid migration module name; rename it to ASCII letters, digits and '_'",
                            path.display()
                        ),
                    )
                    .into());
                }
                modules.push(stem_str);
            }
        }
    }
    modules.sort();
    Ok(modules)
}

/// The `mod.rs` of `migrations_dir` registering its migration files and
/// `adding`, a migration not written yet: its path, current content (none
/// when it is missing) and updated content. The project's own items in
/// mod.rs (seed modules, helpers) are kept.
pub(crate) fn planned_migrations_mod(
    migrations_dir: &Path,
    adding: Option<&str>,
    backend: ProjectOrmBackend,
) -> Result<(std::path::PathBuf, Option<String>, String), Box<dyn std::error::Error>> {
    let mut modules = migration_files(migrations_dir)?;
    modules.extend(adding.map(str::to_owned));
    modules.sort();
    modules.dedup();

    let path = migrations_dir.join("mod.rs");
    let existing = match fs::read_to_string(&path) {
        Ok(existing) => Some(existing),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    let updated = index::render(existing.as_deref(), &modules, backend)?;
    Ok((path, existing, updated))
}

pub async fn create_auto_migration() -> Result<(), Box<dyn std::error::Error>> {
    use colored::*;
    use std::fs;
    use std::path::Path;

    if !crate::generators::is_rullst_project() {
        return Err(crate::ui::error_report::ProjectRequired.into());
    }
    let db_url = auto_migration_database_url()?;

    println!(
        "{}",
        "🔍 Comparing the models with the database schema..."
            .cyan()
            .bold()
    );

    use sqlx::{Row, sqlite::SqlitePoolOptions};
    let pool = SqlitePoolOptions::new()
        .test_before_acquire(false)
        .connect(&db_url)
        .await?;

    let mut db_tables = vec![];
    let rows = sqlx::query(
        "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",
    )
    .fetch_all(&pool)
    .await?;
    for row in rows {
        let table_name: String = row.get("name");
        validate_database_identifier(&table_name, "table")?;
        db_tables.push(table_name);
    }

    let mut db_schema = std::collections::HashMap::new();
    for table in db_tables {
        let mut cols = vec![];
        let pragma_rows = sqlx::query("SELECT name FROM pragma_table_info(?) ORDER BY cid")
            .bind(&table)
            .fetch_all(&pool)
            .await?;
        for prow in pragma_rows {
            let cname: String = prow.get("name");
            validate_database_identifier(&cname, "column")?;
            cols.push(cname);
        }
        db_schema.insert(table, cols);
    }

    let ast_tables = super::schema_diff::extract_tables_from_ast();
    for table in &ast_tables {
        validate_database_identifier(&table.table_name, "table")?;
        for field in &table.fields {
            validate_database_identifier(&field.name, "column")?;
        }
    }

    let timestamp = crate::clock::local_migration_stamp()?;
    let file_stem = format!("m{}_{}", timestamp, "auto_sync");
    // Nothing to add is a success without a migration, so no next step
    // tells the user to apply one.
    let Some(template) = render_auto_migration(&file_stem, &ast_tables, &db_schema)? else {
        let destructive = destructive_differences(&ast_tables, &db_schema);
        if destructive.is_empty() {
            println!(
                "{}",
                "✅ The database is already in sync with the models; no migration was written."
                    .green()
            );
        } else {
            println!(
                "{}",
                "No additive changes, so no migration was written. These database objects have no model; drop them only in a reviewed `cargo rullst make:migration`:"
                    .yellow()
            );
            for (table, column) in destructive {
                match column {
                    Some(column) => println!("  - column {table}.{column}"),
                    None => println!("  - table {table}"),
                }
            }
        }
        return Ok(());
    };

    let migrations_dir = Path::new("src/migrations");
    if !migrations_dir.exists() {
        fs::create_dir_all(migrations_dir)?;
    }
    let migration_path = migrations_dir.join(format!("{}.rs", file_stem));

    fs::write(&migration_path, template)?;
    println!(
        "{}",
        format!(
            "✅ Auto-migration created at '{}'.",
            crate::generators::slash_path(&migration_path)
        )
        .green()
        .bold()
    );

    crate::generators::migration::regenerate_migrations_mod()?;
    crate::cli::next_steps::print(&[crate::cli::next_steps::apply_migration()]);
    Ok(())
}

/// The SQLite `DATABASE_URL` in `.env` that `make:migration:auto` compares the
/// models with. Without one there is nothing to compare, so the command fails
/// (exit status 1) with a report instead of succeeding without a migration.
fn auto_migration_database_url() -> Result<String, Box<dyn std::error::Error>> {
    const MAKE_MIGRATION: &str = "Write the migration with `cargo rullst make:migration <name>` and fill in its up and down steps.";
    if project_orm_backend() == ProjectOrmBackend::Turso {
        return Err(no_migration(
            "make:migration:auto compares the models with a SQLx SQLite database; this project's primary database is Turso.",
            MAKE_MIGRATION,
        ));
    }
    let with_sqlite = "Set `DATABASE_URL=sqlite://db.sqlite?mode=rwc` in .env (projects created with `--database sqlite` have it) and run the command again, or write the migration with `cargo rullst make:migration <name>`.";
    let env_content = match fs::read_to_string(".env") {
        Ok(content) => content,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(no_migration(
                "There is no .env file, so there is no DATABASE_URL to compare the models with.",
                with_sqlite,
            ));
        }
        Err(error) => return Err(error.into()),
    };
    let db_url = env_content
        .lines()
        .find_map(|line| line.strip_prefix("DATABASE_URL="))
        .map(|value| value.replace('"', "").trim().to_string())
        .unwrap_or_default();
    if db_url.is_empty() {
        return Err(no_migration(
            ".env sets no DATABASE_URL (a project created with `--no-database` has none), so there is no database to compare the models with.",
            with_sqlite,
        ));
    }
    if !db_url.starts_with("sqlite:") {
        // The URL may hold credentials, so the report never repeats it.
        return Err(no_migration(
            "DATABASE_URL in .env is not a SQLite URL; make:migration:auto compares the models only with a SQLite database.",
            MAKE_MIGRATION,
        ));
    }
    Ok(db_url)
}

/// Prints the "No migration generated" report; the exit status is 1.
fn no_migration(happened: &str, fix: &str) -> Box<dyn std::error::Error> {
    report("No migration generated", happened, fix)
}

/// Prints a report and returns the error for exit status 1.
fn report(title: &str, happened: &str, fix: &str) -> Box<dyn std::error::Error> {
    use crate::ui::error_report::{self, AlreadyReported, Friendly};
    let friendly = Friendly {
        title: title.to_string(),
        happened: happened.to_string(),
        fix: Some(fix.to_string()),
        docs: Some(
            "https://rullst.github.io/Rullst/book/cli_reference.html#cargo-rullst-makemigration-name",
        ),
    };
    eprint!(
        "{}",
        error_report::render(
            &friendly,
            &[],
            None,
            false,
            crate::ui::style::Style::stderr()
        )
    );
    AlreadyReported::new(1, format!("{title}: {happened}")).into()
}

#[path = "migration_auto.rs"]
mod auto;
#[path = "migration_index.rs"]
mod index;
pub(crate) use auto::{destructive_differences, render_auto_migration};
pub(crate) use index::render as render_migrations_index;

#[cfg(test)]
#[path = "migration_tests.rs"]
mod tests;
