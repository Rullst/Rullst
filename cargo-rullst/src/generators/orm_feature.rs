//! Says when a project lacks the `orm` feature that a command or the code it
//! generated needs. Without it, `rullst::db` and `rullst::orm` do not have the
//! names a generated model or migration imports, and the compiler does not
//! mention the feature.

use colored::*;

/// The `rullst` features that enable `orm`; a test compares them with the
/// facade's manifest.
const ENABLING: [&str; 14] = [
    "capital-quota-sql",
    "capital-webhook-sql",
    "drivers-all",
    "messaging-orm-outbox",
    "orm",
    "orm-pgvector",
    "orm-redis",
    "orm-scout",
    "orm-surrealdb",
    "orm-turso",
    "redis",
    "strict-mysql",
    "strict-postgres",
    "strict-sqlite",
];

/// Prints the hint when the project in the current directory lacks `orm`.
/// `what` needs it: "The generated code" or a command.
pub(crate) fn hint(what: &str) {
    let manifest = std::fs::read_to_string("Cargo.toml").unwrap_or_default();
    if is_missing(&manifest) {
        println!(
            "{}",
            format!(
                "⚠️ {what} needs the `orm` feature of rullst with a database driver, and Cargo.toml enables neither. Add them to the rullst dependency, for example features = [\"orm\", \"strict-sqlite\"] (or strict-postgres, strict-mysql)."
            )
            .yellow()
        );
    }
}

/// Whether `manifest` declares `rullst` and shows that `orm` is off. A
/// dependency whose features are declared elsewhere (`workspace = true`)
/// shows nothing, and neither does a project whose own feature enables it
/// (`db = ["rullst/orm"]`): that feature may be on.
fn is_missing(manifest: &str) -> bool {
    let Ok(manifest) = toml::from_str::<toml::Value>(manifest) else {
        return false;
    };
    let Some(dependency) = manifest
        .get("dependencies")
        .and_then(|dependencies| dependencies.get("rullst"))
    else {
        return false;
    };
    if dependency.get("workspace").is_some() {
        return false;
    }
    let own_feature = manifest
        .get("features")
        .and_then(toml::Value::as_table)
        .into_iter()
        .flat_map(toml::Table::values)
        .filter_map(toml::Value::as_array)
        .flatten()
        .filter_map(toml::Value::as_str)
        .filter_map(|value| {
            value
                .strip_prefix("rullst/")
                .or_else(|| value.strip_prefix("rullst?/"))
        })
        .any(|feature| ENABLING.contains(&feature));
    if own_feature {
        return false;
    }
    !dependency
        .get("features")
        .and_then(toml::Value::as_array)
        .is_some_and(|features| {
            features
                .iter()
                .filter_map(toml::Value::as_str)
                .any(|feature| ENABLING.contains(&feature))
        })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn the_orm_feature_is_found_in_each_dependency_form() {
        for (dependency, missing) in [
            ("rullst = \"13.1\"", true),
            (
                "rullst = { version = \"13.1\", features = [\"studio\"] }",
                true,
            ),
            (
                "rullst = { version = \"13.1\", features = [\"studio\", \"orm\"] }",
                false,
            ),
            (
                "rullst = { version = \"13.1\", features = [\"strict-mysql\"] }",
                false,
            ),
            (
                "[dependencies.rullst]\nversion = \"13.1\"\nfeatures = [\"mail\"]",
                true,
            ),
            (
                "[dependencies.rullst]\nversion = \"13.1\"\nfeatures = [\"redis\"]",
                false,
            ),
            (
                "rullst = { workspace = true, features = [\"mail\"] }",
                false,
            ),
            (
                "rullst = \"13.1\"\n[features]\ndb = [\"rullst/strict-sqlite\"]",
                false,
            ),
            (
                "rullst = { version = \"13.1\", optional = true }\n[features]\ndb = [\"rullst?/orm\"]",
                false,
            ),
            (
                "rullst = \"13.1\"\n[features]\nmail = [\"rullst/mail\", \"other/orm\", \"orm\"]",
                true,
            ),
            ("serde = \"1\"", false),
            ("rullst = ", false),
        ] {
            let manifest = format!("[dependencies]\n{dependency}\n");
            assert_eq!(is_missing(&manifest), missing, "{dependency}");
        }
    }

    /// Follows the facade's `[features]` table; packaged crates do not ship it.
    #[test]
    fn the_enabling_features_are_those_of_the_facade() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../rullst/Cargo.toml");
        let Ok(manifest) = std::fs::read_to_string(path) else {
            return;
        };
        let manifest: toml::Value = toml::from_str(&manifest).unwrap();
        let features = manifest["features"].as_table().unwrap();
        fn enables(features: &toml::Table, name: &str) -> bool {
            name == "orm"
                || features.get(name).is_some_and(|enabled| {
                    enabled
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|next| enables(features, next.as_str().unwrap()))
                })
        }
        let mut enabling = features
            .keys()
            .filter(|name| enables(features, name))
            .map(String::as_str)
            .collect::<Vec<_>>();
        enabling.sort_unstable();
        assert_eq!(enabling, ENABLING);
    }
}
