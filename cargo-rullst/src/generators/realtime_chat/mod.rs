//! Tenant-isolated realtime chat scaffold (`cargo rullst make:chat`).
//!
//! Generates rooms, membership, bounded message history, live SSE delivery
//! with periodic membership revalidation, presence tracking, per-user rate
//! limiting, reporting, and moderator actions on Core realtime + the SQLx
//! database layer. Turso-primary projects are refused before anything is
//! written.

mod controller_template;
mod migration_template;
mod models_template;

#[cfg(test)]
mod tests;

use crate::generators::chat::ensure_rullst_features;
use crate::generators::consumer_files::{self, Edit};
use crate::generators::migration::planned_migrations_mod;
use crate::generators::output_guard::reject_existing;
use crate::generators::{
    ProjectOrmBackend, insert_module_declaration, is_rullst_project,
    project_orm_backend_from_manifest,
};
use std::fs;
use std::io::{Error as IoError, ErrorKind};
use std::path::{Path, PathBuf};

const MODEL_PATH: &str = "src/models/realtime_chat.rs";
const CONTROLLER_PATH: &str = "src/controllers/realtime_chat.rs";

/// What the application adds after `make:chat`, printed as next steps.
pub(crate) const NEXT_STEPS: [&str; 3] = [
    "Create a `ChatHub::new()`, keep a clone, and mount `controllers::realtime_chat::router(hub.clone())` behind your authenticated TenantContext + UserContext middleware.",
    "Serve with `Server::new(app).run_with_shutdown(3000, hub.shutdown_signal())`: it drains on Ctrl+C and SIGTERM like `Server::run`, and ends the open chat streams first, which would otherwise hold the drain for up to 30 minutes.",
    "Rooms and memberships are yours to create (`ChatRoom`, `ChatRoomMember` with role `member` or `moderator`); every chat route answers 403 or 404 until they exist. `/chat/rooms/{id}` renders a page that loads htmx and /static/htmx-ext-sse-2.2.4.js.",
];

/// Why `make:chat` refuses a Turso-primary project.
pub(crate) const TURSO_REFUSAL: &str = "make:chat needs the SQLx database layer (SQLite, PostgreSQL, MySQL or MariaDB): its models and controller use SQLx query builders, and there is no Turso version of them. Realtime chat cannot be generated in this Turso-primary project; nothing was written";

/// Scaffolds tenant-isolated realtime chat rooms, models, controller, and a
/// reversible migration in the current Rullst project.
pub fn scaffold_realtime_chat() -> Result<(), Box<dyn std::error::Error>> {
    scaffold_realtime_chat_in(Path::new("."))
}

pub(crate) fn scaffold_realtime_chat_in(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    if !is_rullst_project_in(root) {
        return Err(IoError::new(
            ErrorKind::InvalidInput,
            "make:chat must be run inside a Rullst project",
        )
        .into());
    }
    require_sqlx(project_orm_backend_in(root))?;

    let edits = plan(root)?;
    let migration_stem = edits.migration_stem;
    consumer_files::apply(&edits.edits)?;

    println!("✅ Tenant-isolated realtime chat scaffolded.");
    println!(
        "👉 Generated {MODEL_PATH}, {CONTROLLER_PATH}, and reversible migration {migration_stem}."
    );
    for step in NEXT_STEPS {
        println!("👉 {step}");
    }
    Ok(())
}

fn is_rullst_project_in(root: &Path) -> bool {
    if root == Path::new(".") {
        return is_rullst_project();
    }
    let cargo_toml = root.join("Cargo.toml");
    fs::read_to_string(cargo_toml)
        .map(|content| content.contains("rullst"))
        .unwrap_or(false)
}

/// The primary ORM of the project at `root`, read from its manifest the way
/// every other generator reads it.
fn project_orm_backend_in(root: &Path) -> ProjectOrmBackend {
    fs::read_to_string(root.join("Cargo.toml"))
        .map(|manifest| project_orm_backend_from_manifest(&manifest))
        .unwrap_or(ProjectOrmBackend::Sqlx)
}

/// Refuses a Turso-primary project with [`TURSO_REFUSAL`].
fn require_sqlx(backend: ProjectOrmBackend) -> Result<(), IoError> {
    match backend {
        ProjectOrmBackend::Sqlx => Ok(()),
        ProjectOrmBackend::Turso => Err(IoError::new(ErrorKind::Unsupported, TURSO_REFUSAL)),
    }
}

/// Every file `make:chat` writes, prepared and checked before the first
/// write: a refusal or a failure leaves the project as it was, so the
/// command can be run again.
struct Plan {
    edits: Vec<Edit>,
    migration_stem: String,
}

fn plan(root: &Path) -> Result<Plan, Box<dyn std::error::Error>> {
    let timestamp = crate::clock::local_migration_stamp()?;
    let migration_stem = format!("m{timestamp}_create_realtime_chat_tables");
    let migration = format!("src/migrations/{migration_stem}.rs");
    let outputs = [MODEL_PATH, CONTROLLER_PATH, migration.as_str()];
    // Named relative to the project when make:chat runs in it.
    let shown = outputs
        .iter()
        .map(|rel| {
            if root == Path::new(".") {
                PathBuf::from(rel)
            } else {
                root.join(rel)
            }
        })
        .collect::<Vec<_>>();
    reject_existing("realtime chat scaffold", &shown, "; nothing was written")?;

    let root = consumer_files::project_root(root)?;
    let migrations = root.join("src/migrations");
    let created = outputs.map(|rel| root.join(rel));

    let manifest_path = root.join("Cargo.toml");
    let manifest = consumer_files::read(&manifest_path)?;
    let updated_manifest = ensure_rullst_features(&manifest, &["orm", "security"])?;

    let [model, controller, migration] = created;
    let mut edits = vec![
        Edit::create(model, render_models().to_owned())?,
        Edit::create(controller, render_controller().to_owned())?,
        Edit::create(migration, render_migration(&migration_stem))?,
        Edit::replace(manifest_path, manifest.clone(), updated_manifest),
    ];
    edits.push(with_modules(
        root.join("src/models/mod.rs"),
        &["realtime_chat"],
    )?);
    edits.push(with_modules(
        root.join("src/controllers/mod.rs"),
        &["realtime_chat"],
    )?);
    let entry = ["src/lib.rs", "src/main.rs"]
        .into_iter()
        .map(|rel| root.join(rel))
        .find(|path: &PathBuf| path.exists())
        .ok_or_else(|| {
            IoError::new(
                ErrorKind::NotFound,
                "Rullst project has neither src/lib.rs nor src/main.rs",
            )
        })?;
    edits.push(with_modules(entry, &["models", "controllers"])?);
    let (index, existing, updated) = planned_migrations_mod(
        &migrations,
        Some(&migration_stem),
        project_orm_backend_from_manifest(&manifest),
    )?;
    edits.push(match existing {
        Some(existing) => Edit::replace(index, existing, updated),
        None => Edit::create(index, updated)?,
    });
    Ok(Plan {
        edits,
        migration_stem,
    })
}

/// `path` with a `pub mod` declaration for each of `names` it does not
/// declare yet, as `register_mod_ast` writes it; a missing file is created.
fn with_modules(path: PathBuf, names: &[&str]) -> Result<Edit, Box<dyn std::error::Error>> {
    let existing = match consumer_files::read(&path) {
        Ok(existing) => Some(existing),
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    let mut updated = existing.clone().unwrap_or_default();
    for name in names {
        let declared = syn::parse_file(&updated).is_ok_and(|file| {
            file.items
                .iter()
                .any(|item| matches!(item, syn::Item::Mod(item) if item.ident == name))
        });
        if !declared {
            updated = insert_module_declaration(&updated, name, &format!("pub mod {name};"));
        }
    }
    Ok(match existing {
        Some(existing) => Edit::replace(path, existing, updated),
        None => Edit::create(path, updated)?,
    })
}

pub(crate) fn render_models() -> &'static str {
    models_template::MODELS
}

pub(crate) fn render_controller() -> &'static str {
    controller_template::CONTROLLER
}

pub(crate) fn render_migration(stem: &str) -> String {
    migration_template::render(stem)
}
