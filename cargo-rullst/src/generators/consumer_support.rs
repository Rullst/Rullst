//! Shared checks for opt-in consumers installed in recognized starter projects.
use super::consumer_files;
use quote::ToTokens;
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use toml_edit::{Array, DocumentMut, InlineTable, Item, Value};

#[path = "consumer_privacy_version.rs"]
mod privacy_version;

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

/// `source` normalized by rustfmt; the error names rustfmt when it is
/// missing, hangs or refuses the source.
pub(crate) fn formatted(source: &str) -> Result<String, Box<dyn std::error::Error>> {
    Ok(super::rustfmt::formatted(source)?)
}

pub(super) fn equivalent(left: &str, right: &str) -> Result<bool, Box<dyn std::error::Error>> {
    let left = syn::parse_file(left)?.into_token_stream().to_string();
    let right = syn::parse_file(right)?.into_token_stream().to_string();
    Ok(left == right || formatted(&left)? == formatted(&right)?)
}

/// Checks the unmodified SaaS authentication, or the same files after
/// `make:mfa` wired its second step into `login_submit`; a refusal ends with
/// `remedy`, what the calling generator offers a project without it.
pub(super) fn recognized_auth(
    root: &Path,
    consumer: &str,
    remedy: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let baseline = match consumer {
        "saas" => crate::blueprints::saas::file_manifest(
            "unused",
            false,
            "Active Record",
            "Zero-Bundle HTMX",
        ),
        _ => return Err(invalid("unknown authenticated starter").into()),
    };
    for name in [
        "src/middlewares/auth_middleware.rs",
        "src/controllers/auth_controller.rs",
    ] {
        let expected = baseline
            .iter()
            .find(|(path, _)| *path == name)
            .ok_or_else(|| invalid("authentication template is missing"))?;
        let state = match consumer_files::read(&root.join(name)) {
            Ok(source) if equivalent(&source, &expected.1)? => continue,
            // `make:mfa` adds its second step to `login_submit`; these
            // consumers do not touch that function, so the wired controller
            // is still the recognized one, as in the reverse order.
            // An earlier `make:mfa` wrote another call.
            Ok(source)
                if name == "src/controllers/auth_controller.rs"
                    && crate::generators::auth::mfa::wired_logins(&expected.1)?
                        .iter()
                        .map(|wired| equivalent(&source, wired))
                        .collect::<Result<Vec<_>, _>>()?
                        .contains(&true) =>
            {
                continue;
            }
            Ok(_) => "differs from the starter's",
            Err(error) if error.kind() == io::ErrorKind::NotFound => "is missing",
            Err(error) => return Err(error.into()),
        };
        return Err(invalid(&format!(
            "this generator installs only into the recognized SaaS authentication: the unmodified auth_controller.rs and auth_middleware.rs of `cargo rullst new <name> --blueprint saas`, and {name} {state}. {remedy}"
        ))
        .into());
    }
    Ok(())
}

/// Whether the starter registers its login sessions: its
/// `src/middlewares/auth_middleware.rs` declares `pub async fn
/// start_session` (since 13.0.0-alpha.6). Starters made before issue
/// stateless session-epoch cookies, and consumers that sign accounts in
/// follow what the project has.
pub(super) fn registers_sessions(root: &Path) -> bool {
    consumer_files::read(&root.join("src/middlewares/auth_middleware.rs"))
        .ok()
        .and_then(|source| syn::parse_file(&source).ok())
        .is_some_and(|file| {
            file.items.iter().any(|item| {
                matches!(item, syn::Item::Fn(function)
                    if function.sig.ident == "start_session"
                        && function.sig.asyncness.is_some()
                        && matches!(function.vis, syn::Visibility::Public(_)))
            })
        })
}

pub(super) fn privacy_source(
    source: Option<&Path>,
    module: &str,
) -> Result<Option<PathBuf>, Box<dyn std::error::Error>> {
    let Some(source) = source else {
        return Ok(None);
    };
    let source = source.canonicalize()?;
    let privacy: toml::Value = toml::from_str(&fs::read_to_string(source.join("Cargo.toml"))?)?;
    let package = privacy
        .get("package")
        .and_then(toml::Value::as_table)
        .ok_or_else(|| invalid("privacy source has no package table"))?;
    if package.get("name").and_then(toml::Value::as_str) != Some("rullst-privacy")
        || package.get("version").and_then(toml::Value::as_str) != Some(env!("CARGO_PKG_VERSION"))
        || !source.join(module).is_file()
    {
        return Err(invalid("source must be the privacy package matching this CLI version").into());
    }
    Ok(Some(source))
}

/// Names the package binary in `default-run`, so the second binary these
/// consumers add (an initialization step) leaves ordinary `cargo run` alone.
/// A custom binary inventory needs manual integration.
pub(super) fn default_run(manifest: &mut DocumentMut) -> Result<(), Box<dyn std::error::Error>> {
    let package = manifest
        .get("package")
        .and_then(toml_edit::Item::as_table_like)
        .ok_or_else(|| invalid("project package table is missing"))?;
    if package.get("autobins").is_some() || manifest.get("bin").is_some() {
        return Err(invalid(
            "custom binary inventory requires manual store initialization integration",
        )
        .into());
    }
    if package.get("default-run").is_none() {
        let name = package
            .get("name")
            .and_then(toml_edit::Item::as_str)
            .ok_or_else(|| invalid("project package name is missing"))?
            .to_owned();
        manifest["package"]["default-run"] = toml_edit::value(name);
    }
    Ok(())
}

/// Whether the project's primary database is PostgreSQL (the `strict-postgres`
/// profile `cargo rullst new --database postgres` selects).
pub(super) fn primary_postgres(manifest: &DocumentMut) -> bool {
    ["rullst", "rullst-orm"].iter().any(|name| {
        manifest
            .get("dependencies")
            .and_then(|dependencies| dependencies.get(name))
            .and_then(|dependency| dependency.get("features"))
            .and_then(|features| features.as_array())
            .is_some_and(|features| {
                features
                    .iter()
                    .any(|feature| feature.as_str() == Some("strict-postgres"))
            })
    })
}

/// Compose only the known registry or explicit local dependency from these consumers.
/// Unknown source/defaults/keys require manual review, never replacement; a
/// requirement from another release names the expected one and the upgrade.
pub(super) fn privacy_dependency(
    root: &Path,
    manifest: &mut DocumentMut,
    source: Option<&Path>,
    extra: &[&str],
) -> Result<(), Box<dyn std::error::Error>> {
    if manifest
        .get("dependencies")
        .and_then(|deps| deps.get("rullst"))
        .is_none()
    {
        return Err(
            invalid("run this consumer generator inside a generated Rullst project").into(),
        );
    }
    let allowed = [
        "age-assurance",
        "challenge-tokens",
        "sqlite",
        "postgres",
        "consent",
        "consent-sqlite",
        "consent-postgres",
    ];
    let mut features = Vec::new();
    // An accepted existing requirement is kept as written.
    let mut version = None;
    if let Some(existing) = manifest["dependencies"].get("rullst-privacy") {
        let table = existing
            .as_inline_table()
            .ok_or_else(|| invalid("existing privacy dependency requires manual review"))?;
        let matching_source = match (table.get("path"), source) {
            (None, None) => true,
            (Some(path), Some(expected)) => path
                .as_str()
                .map(|path| root.join(path).canonicalize().map(|path| path == expected))
                .transpose()?
                .unwrap_or(false),
            _ => false,
        };
        if !matching_source
            || table.get("default-features").and_then(Value::as_bool) != Some(false)
            || table
                .iter()
                .any(|(key, _)| !["path", "version", "default-features", "features"].contains(&key))
        {
            return Err(invalid(
                "existing privacy dependency differs from the selected source, default features or keys; review it manually",
            )
            .into());
        }
        let cli_version = env!("CARGO_PKG_VERSION");
        let existing_version = table.get("version").and_then(Value::as_str).unwrap_or("");
        if !privacy_version::accepted(existing_version, cli_version) {
            return Err(privacy_version::mismatch(existing_version, cli_version).into());
        }
        version = Some(existing_version.trim().to_string());
        let array = table
            .get("features")
            .and_then(Value::as_array)
            .ok_or_else(|| invalid("existing privacy features are not explicit"))?;
        for feature in array {
            let feature = feature
                .as_str()
                .filter(|feature| allowed.contains(feature))
                .ok_or_else(|| invalid("unknown privacy feature requires manual review"))?;
            if !features.contains(&feature) {
                features.push(feature);
            }
        }
    }
    for feature in extra {
        if !allowed.contains(feature) {
            return Err(invalid("unsupported privacy feature").into());
        }
        if !features.contains(feature) {
            features.push(feature);
        }
    }
    let mut dependency = InlineTable::new();
    if let Some(source) = source {
        dependency.insert(
            "path",
            Value::from(
                source
                    .to_str()
                    .ok_or_else(|| invalid("privacy source path must be UTF-8"))?,
            ),
        );
    }
    let version =
        version.unwrap_or_else(|| privacy_version::requirement(env!("CARGO_PKG_VERSION")));
    dependency.insert("version", Value::from(version));
    dependency.insert("default-features", Value::from(false));
    dependency.insert(
        "features",
        Value::Array(features.into_iter().collect::<Array>()),
    );
    manifest["dependencies"]["rullst-privacy"] = Item::Value(Value::InlineTable(dependency));
    Ok(())
}

#[cfg(test)]
#[path = "consumer_support_tests.rs"]
mod tests;
