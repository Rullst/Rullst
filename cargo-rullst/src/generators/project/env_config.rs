// cargo-rullst/src/generators/project/env_config.rs — Environment, gitignore and linker configuration.

use crate::blueprints::SAAS_BLUEPRINT_ID;
use crate::generators::project::PolyglotIntegration;
use crate::generators::project::has_binary;
use rand::distr::{Alphanumeric, SampleString};
use std::fs;
use std::path::Path;

/// The Linux hosts a generated project is commonly built on.
const LINUX_TARGETS: [&str; 2] = ["x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu"];

/// `.cargo/config.toml` selecting `linker` (mold or lld) for every Linux
/// target in [`LINUX_TARGETS`], or only unpacked debug information without one.
pub(crate) fn cargo_config(linker: Option<&str>) -> String {
    let mut config_toml = String::from(
        r#"# 🚀 Rullst Compiler & Linker Optimization Configuration
# Selects the linkers found on the machine that generated this project.
# Host-local: the generated .gitignore and .dockerignore exclude this file so
# CI runners and container builds without mold/lld do not inherit it.
# Windows uses the toolchain's supported linker and debug-information defaults.

"#,
    );
    let flags = match linker {
        Some(linker) => {
            format!(r#""-C", "link-arg=-fuse-ld={linker}", "-C", "split-debuginfo=unpacked""#)
        }
        None => r#""-C", "split-debuginfo=unpacked""#.to_string(),
    };
    for target in LINUX_TARGETS {
        config_toml.push_str(&format!("[target.{target}]\nrustflags = [{flags}]\n\n"));
    }
    config_toml
}

/// The `[database]` lines of a new SQLite project's `Rullst.toml`: the
/// write-ahead log, which lets reads run without locking the database file
/// for every statement, and how to turn it off where it cannot work.
pub(crate) const SQLITE_WAL_SETTING: &str = r#"# WAL: reads stop locking the file per query; set "delete" for a database on NFS/SMB storage.
sqlite_journal_mode = "wal"
"#;

/// The `[app]` section of a new `Rullst.toml`: the changes
/// `behavior = "13.1"` switches on, as `cargo rullst upgrade` lists them.
const APP_BEHAVIOR_SECTION: &str = r#"[app]
# Opts in to the Rullst 13.1 defaults:
# - release builds refuse to start unless RULLST_ENV, APP_ENV or [app] env is set;
# - the security baseline shares Extension<Arc<SecurityConfig>>: a handler that
#   extracts Extension<SecurityConfig> answers 500;
# - the WAF adds rules in staging and production that also refuse content such as
#   an inline SVG or `window.onload = init` (see [security] waf_body_exempt_fields);
# - Server::rate_limit answers 429 before the WAF and CSRF checks run;
# - the CSRF cookie is not set on a response that a shared cache may store
#   (a Cache-Control without no-store or private, such as max-age=300);
# - transactions are strict: Orm::transaction reports a failed statement its
#   closure ignored (PostgreSQL), and Orm::raw refuses COMMIT and ROLLBACK there.
# https://rullst.github.io/Rullst/book/migration-v13.html#what-app-behavior--131-switches
behavior = "13.1"
"#;

pub fn generate_env_and_configs(
    path: &Path,
    db_needed: bool,
    db_provider: &str,
    polyglot_integrations: &[PolyglotIntegration],
    blueprint_selection: usize,
    app_key: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let cargo_dir = path.join(".cargo");
    fs::create_dir_all(&cargo_dir)?;

    let has_mold = has_binary("mold");
    let has_lld = has_binary("lld") || has_binary("lld-link");

    let linker = if !cfg!(target_os = "linux") {
        None
    } else if has_mold {
        Some("mold")
    } else if has_lld {
        Some("lld")
    } else {
        None
    };
    let config_toml = cargo_config(linker);

    fs::write(cargo_dir.join("config.toml"), config_toml)?;

    let mut rullst_toml = String::from(APP_BEHAVIOR_SECTION);
    if db_needed && db_provider != "Turso" {
        let (db_url, journal) = match db_provider {
            "Postgres" => ("postgres://user:password@localhost:5432/db", ""),
            "MySQL" | "MariaDB" => ("mysql://user:password@localhost:3306/db", ""),
            _ => ("sqlite://db.sqlite", SQLITE_WAL_SETTING),
        };
        rullst_toml.push_str(&format!(
            r#"
[database]
url = "{db_url}"
{journal}"#
        ));
    }
    if blueprint_selection == SAAS_BLUEPRINT_ID {
        // The starter selects Stripe explicitly. Chromium checks form-action
        // again after the local checkout POST's HTTP 303 handoff.
        let billing_csp = rullst_core::config::DEFAULT_CSP_TEMPLATE.replace(
            "form-action 'self'",
            "form-action 'self' https://checkout.stripe.com",
        );
        rullst_toml.push_str(&format!(
            r#"
[security]
# This exact path must also remain wrapped by rullst-capital signature verification.
# src/main.rs registers it as a signed machine endpoint, so the WAF does not
# refuse a verified Stripe event for text a payer typed.
csrf_signed_webhook_paths = ["/billing/webhook"]
# Matches the starter's explicit Stripe selection. Review this exact origin when
# changing providers; never use https: or a wildcard for hosted checkout.
# Validate the provider URL on the server too. CSP does not establish ownership.
csp = "{billing_csp}"
"#,
        ));
    }
    fs::write(path.join("Rullst.toml"), rullst_toml)?;

    let gitignore_content = format!(
        r#"# Rust build artifacts
/target

# Commit Cargo.lock for reproducible application/deployment builds.

# Rullst: Database
{LOCAL_DATABASE_IGNORES}
# Rullst: Environment & Secrets
.env
.env.*
!.env.example
# Development APP_KEY that `rullst::auth::get_app_key()` writes without APP_KEY
.rullst_dev_key

# Rullst: host-local linker selection (mold/lld when found)
/.cargo/config.toml

# IDEs and OS files
.vscode/
.idea/
.DS_Store
"#,
        LOCAL_DATABASE_IGNORES = super::docker::LOCAL_DATABASE_IGNORES
    );
    fs::write(path.join(".gitignore"), gitignore_content)?;

    let db_url = match db_provider {
        "Postgres" => "postgres://user:password@localhost:5432/db".to_string(),
        "MySQL" | "MariaDB" => "mysql://user:password@localhost:3306/db".to_string(),
        _ => "sqlite://db.sqlite?mode=rwc".to_string(),
    };

    let mut env_content = format!(
        r#"# Rullst Application Environment Configuration
APP_KEY={app_key}
RULLST_ENV=development
"#,
        app_key = app_key
    );

    let mut env_example_content = r#"APP_KEY=REPLACE_WITH_YOUR_32_CHAR_RANDOM_KEY
RULLST_ENV=development
"#
    .to_string();

    if db_needed && db_provider != "Turso" {
        let db_env_str = format!(
            "\n# ── Database ──────────────────────────────────────────────────\nDATABASE_URL={}\n",
            db_url
        );
        env_content.push_str(&db_env_str);
        env_example_content.push_str(&db_env_str);
    }

    for integration in polyglot_integrations {
        let (development, example) = match integration {
            PolyglotIntegration::Turso => (
                "\n# ── Turso / libSQL edge SQL ───────────────────────────────────\nTURSO_DATABASE_URL=mock_local\nTURSO_AUTH_TOKEN=\nTURSO_OFFLINE_PATH=turso-development.db\n",
                "\n# ── Turso / libSQL edge SQL ───────────────────────────────────\nTURSO_DATABASE_URL=\nTURSO_AUTH_TOKEN=\nTURSO_OFFLINE_PATH=turso-development.db\n",
            ),
            PolyglotIntegration::SurrealDb => (
                "\n# ── SurrealDB document and graph store ─────────────────────────\nSURREALDB_URL=mock_local\nSURREALDB_NAMESPACE=rullst\nSURREALDB_DATABASE=development\nSURREALDB_TOKEN=\n",
                "\n# ── SurrealDB document and graph store ─────────────────────────\nSURREALDB_URL=\nSURREALDB_NAMESPACE=\nSURREALDB_DATABASE=\nSURREALDB_TOKEN=\n",
            ),
        };
        env_content.push_str(development);
        env_example_content.push_str(example);
    }

    // `Mail` facade sends (such as `make:mail` mailables) take this sender
    // when a message sets none. Development falls back to the log driver;
    // staging and production need an explicit MAIL_DRIVER before sending.
    let mail_template = r#"
# ── Mail ──────────────────────────────────────────────────────
# The Mail facade reads these from the process environment, then this file.
# Default sender for messages without `from`, e.g. MAIL_FROM="App <no-reply@example.com>";
# use an address your mail provider has verified.
MAIL_FROM=
# Staging/production must select a driver before sending mail, e.g.:
# MAIL_DRIVER=resend
"#;
    env_content.push_str(mail_template);
    env_example_content.push_str(mail_template);

    if blueprint_selection == SAAS_BLUEPRINT_ID {
        // The SaaS starter admits its own administrators to Nexus.
        let nexus_template = r#"
# ── Nexus Admin ──
# Release builds open /nexus to signed-in users whose `is_admin` is true; no
# NEXUS_ADMIN_* credentials are used. Grant the first administrator with
# UPDATE users SET is_admin = TRUE WHERE email = 'you@example.com';
"#;
        env_content.push_str(nexus_template);
        env_example_content.push_str(nexus_template);

        // Reset links must never be built from the request's Host header.
        let origin_template = r#"
# ── Public origin ──
# Canonical HTTPS origin (no path) that password reset emails link to, e.g.
# https://app.example.com. Unset, development links use http://localhost:3000
# and staging/production send no reset link.
RULLST_PUBLIC_ORIGIN=
# Product name in the subject and heading of account emails; unset, the
# package name is used.
APP_NAME=
"#;
        env_content.push_str(origin_template);
        env_example_content.push_str(origin_template);
    }

    if blueprint_selection == SAAS_BLUEPRINT_ID {
        let billing_template = r#"
# ── Billing (required in production) ──
# Generated billing code reads these from the process environment, then this file.
BILLING_PROVIDER=stripe
# Stripe platform account ID; complete setup is documented in BILLING.md.
BILLING_ACCOUNT_ID=
# Live keys require this explicit acknowledgement after reviewing BILLING.md.
# BILLING_LIVE_ACKNOWLEDGEMENT=I_UNDERSTAND_REAL_CHARGES
# Stripe is the generated provider; review Rullst.toml security.csp form-action
# before replacing it with an application-owned gateway adapter.
# `mock_` values select the local billing fixture, which never reaches Stripe.
# Staging and production refuse empty values; production also refuses `mock_`.
BILLING_API_KEY=__BILLING_API_KEY__
BILLING_WEBHOOK_SECRET=__BILLING_WEBHOOK_SECRET__
BILLING_REDIRECT_URL=http://localhost:3000/dashboard
BILLING_ALLOWED_PLAN_IDS=price_starter,price_pro
# Optional plan-gated report; configure an explicit subset before enabling access.
BILLING_REPORT_PLAN_IDS=
"#;
        // The development file keeps the fixture explicitly; the example
        // stays empty, so a deployment copied from it fails closed.
        env_content.push_str(
            &billing_template
                .replace("__BILLING_API_KEY__", "mock_billing_api_key")
                .replace("__BILLING_WEBHOOK_SECRET__", "mock_billing_webhook_secret"),
        );
        env_example_content.push_str(
            &billing_template
                .replace("__BILLING_API_KEY__", "")
                .replace("__BILLING_WEBHOOK_SECRET__", ""),
        );
    }

    // Every starter's `src/main.rs` carries the monitor wiring, commented out.
    env_content.push_str(MONITOR_TEMPLATE);
    env_example_content.push_str(MONITOR_TEMPLATE);

    fs::write(path.join(".env"), &env_content)?;
    fs::write(path.join(".env.example"), &env_example_content)?;

    // No database file is written: development opens `db.sqlite` from the
    // `.env` DATABASE_URL (`mode=rwc`), which creates it on first start.

    Ok(())
}

/// The production monitor's token setting, commented out like the
/// `with_monitor` wiring of the Blank and SaaS starters.
const MONITOR_TEMPLATE: &str = r#"
# ── Production monitor (off) ──
# Bearer tokens for GET /_rullst/monitor/v1, read only after you uncomment
# `with_monitor` in src/main.rs. Use at least 32 random bytes per token, e.g.
# `openssl rand -base64 32`; separate several with commas. Guide:
# https://rullst.github.io/Rullst/book/production-monitoring.html
# RULLST_MONITOR_TOKENS=
"#;

/// Appends the bearer token of the Blank JSON API starter's machine endpoints:
/// a random value to `.env` and an empty entry to `.env.example`.
pub(crate) fn append_api_token(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    const SECTION: &str = "\n# ── JSON API ──────────────────────────────────────────────────\n# Bearer token for the JSON write routes: `Authorization: Bearer <API_TOKEN>`.\n# Use 32 to 200 random characters; rotate it before deployment.\n";
    let token = Alphanumeric.sample_string(&mut rand::rng(), 48);
    for (file, value) in [(".env", token.as_str()), (".env.example", "")] {
        let mut content = fs::read_to_string(path.join(file))?;
        content.push_str(SECTION);
        content.push_str(&format!("API_TOKEN={value}\n"));
        fs::write(path.join(file), content)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "env_config_tests.rs"]
mod tests;
