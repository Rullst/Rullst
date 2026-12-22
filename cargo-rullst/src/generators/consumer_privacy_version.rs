//! The `rullst-privacy` requirement the privacy consumers (`make:age-gate`,
//! `make:privacy`) write, and the error for an existing one from another
//! release.

use crate::generators::project::cargo_toml::version_requirement;
use std::io;

/// The requirement a new dependency gets: the CLI's version, exact for a
/// prerelease (a caret would admit later prereleases) and a caret for a
/// stable release, as `cargo rullst new` writes for `rullst`.
pub(super) fn requirement(cli_version: &str) -> String {
    version_requirement(cli_version)
}

/// Whether an existing requirement is the one this CLI writes, or the exact
/// pin `cargo rullst upgrade` writes for the same version. The caret may be
/// spelled out only for a stable CLI: `^13.1.0-rc.2` and the bare
/// `13.1.0-rc.2` mean the same to Cargo and both admit later releases.
pub(super) fn accepted(existing: &str, cli_version: &str) -> bool {
    let existing = existing.trim();
    let expected = requirement(cli_version);
    existing == expected
        || existing == format!("={cli_version}")
        || (expected == cli_version && existing.strip_prefix('^') == Some(cli_version))
}

/// The error for a requirement from another release, naming the expected one
/// and the way to move the project to it.
pub(super) fn mismatch(existing: &str, cli_version: &str) -> io::Error {
    let expected = requirement(cli_version);
    io::Error::new(
        io::ErrorKind::InvalidInput,
        format!(
            "Cargo.toml pins `rullst-privacy = \"{existing}\"`, but this cargo-rullst {cli_version} \
             generates code for `rullst-privacy = \"{expected}\"`. Run `cargo rullst upgrade \
             --dry-run`, then `cargo rullst upgrade`, which moves every Rullst pin to \
             {cli_version}; or set the `version` of `rullst-privacy` to \"{expected}\" and run \
             `cargo update`. Nothing was written."
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prerelease_cli_pins_exactly_and_a_stable_cli_uses_a_caret() {
        assert_eq!(requirement("13.1.0-rc.2"), "=13.1.0-rc.2");
        assert_eq!(requirement("13.1.0"), "13.1.0");
    }

    #[test]
    fn the_cli_requirement_and_the_upgrade_pin_are_accepted() {
        for (existing, cli, expected) in [
            ("=13.1.0-rc.2", "13.1.0-rc.2", true),
            ("13.1.0-rc.2", "13.1.0-rc.2", false),
            ("^13.1.0-rc.2", "13.1.0-rc.2", false),
            ("^=13.1.0-rc.2", "13.1.0-rc.2", false),
            ("=13.1.0-rc.1", "13.1.0-rc.2", false),
            ("13.1.0", "13.1.0", true),
            ("^13.1.0", "13.1.0", true),
            ("=13.1.0", "13.1.0", true),
            ("=13.1.0", "13.1.1", false),
            ("13", "13.1.0", false),
            ("=13.0.0", "13.1.0", false),
        ] {
            assert_eq!(accepted(existing, cli), expected, "{existing} with {cli}");
        }
    }

    #[test]
    fn a_mismatch_names_both_requirements_and_the_upgrade() {
        let message = mismatch("=13.0.0", "13.1.0").to_string();
        for part in [
            "`rullst-privacy = \"=13.0.0\"`",
            "cargo-rullst 13.1.0",
            "`rullst-privacy = \"13.1.0\"`",
            "cargo rullst upgrade --dry-run",
            "Nothing was written.",
        ] {
            assert!(message.contains(part), "{part}: {message}");
        }
        assert!(
            mismatch("13.1.0", "13.1.1-rc.1")
                .to_string()
                .contains("\"=13.1.1-rc.1\"")
        );
    }
}
