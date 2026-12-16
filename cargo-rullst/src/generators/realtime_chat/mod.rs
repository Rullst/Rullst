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
use crate::generators::migration::regenerate_migrations_mod;
use crate::generators::{
    ProjectOrmBackend, is_rullst_project, project_orm_backend_from_manifest, register_mod_ast,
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

    reject_existing_outputs(root)?;
    let timestamp = crate::clock::local_migration_stamp()?;
    let migration_stem = format!("m{timestamp}_create_realtime_chat_tables");
    let migration_path = root
        .join("src/migrations")
        .join(format!("{migration_stem}.rs"));
    if migration_path.exists() {
        return Err(IoError::new(
            ErrorKind::AlreadyExists,
            format!("refusing to overwrite {}", migration_path.display()),
        )
        .into());
    }

    let manifest_path = root.join("Cargo.toml");
    let manifest = fs::read_to_string(&manifest_path)?;
    let updated_manifest = ensure_rullst_features(&manifest, &["orm", "security"])?;

    fs::create_dir_all(root.join("src/models"))?;
    fs::create_dir_all(root.join("src/controllers"))?;
    fs::create_dir_all(root.join("src/migrations"))?;

    fs::write(root.join(MODEL_PATH), render_models())?;
    fs::write(root.join(CONTROLLER_PATH), render_controller())?;
    fs::write(&migration_path, render_migration(&migration_stem))?;
    fs::write(&manifest_path, updated_manifest)?;

    register_mod_ast(&root.join("src/models/mod.rs"), "realtime_chat")?;
    register_mod_ast(&root.join("src/controllers/mod.rs"), "realtime_chat")?;
    register_root_modules(root)?;

    if root == Path::new(".") {
        regenerate_migrations_mod()?;
    }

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

fn reject_existing_outputs(root: &Path) -> Result<(), IoError> {
    let collisions = [MODEL_PATH, CONTROLLER_PATH]
        .into_iter()
        .filter(|path| root.join(path).exists())
        .collect::<Vec<_>>();
    if collisions.is_empty() {
        return Ok(());
    }
    Err(IoError::new(
        ErrorKind::AlreadyExists,
        format!(
            "refusing to overwrite existing realtime chat scaffold: {}",
            collisions.join(", ")
        ),
    ))
}

fn register_root_modules(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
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
    register_mod_ast(&entry, "models")?;
    register_mod_ast(&entry, "controllers")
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
