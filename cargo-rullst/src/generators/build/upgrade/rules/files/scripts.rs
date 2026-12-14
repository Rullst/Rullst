//! Scripts, workflows, Makefiles and justfiles that run CLI commands which
//! later releases removed or changed, or read what the health probes no
//! longer report. Each predicate reads one line.

use super::super::alpha6_defaults::reads_probe_version;
use super::super::catalog::{
    ACADEMY_REMOVED, BLUEPRINTS_REMOVED, CLI_AI_REMOVED, CLI_SELF_UPDATE,
    DEPLOY_GENERATORS_REMOVED, DEPLOY_TARGETS_REMOVED, HEALTH_FRAMEWORK_VERSION,
    ISLAND_COMMANDS_REMOVED, LIVE_COMMAND_REMOVED, MIGRATION_AUTO_STATUS, OMNI_REMOVED,
    WORKFLOW_CLI_PIN,
};
use super::{Rule, line_of};

/// A predicate over one script line.
type LineCheck = fn(&str) -> bool;

/// Each script rule with the line predicate that locates it.
const CHECKS: [(&Rule, LineCheck); 11] = [
    (&OMNI_REMOVED, runs_omni),
    (&CLI_AI_REMOVED, runs_removed_cli_command),
    (&CLI_SELF_UPDATE, runs_removed_update_command),
    (&DEPLOY_TARGETS_REMOVED, runs_removed_deploy_target),
    (&DEPLOY_GENERATORS_REMOVED, runs_removed_generator),
    (&MIGRATION_AUTO_STATUS, runs_migration_auto),
    (&BLUEPRINTS_REMOVED, passes_removed_blueprint),
    (&ISLAND_COMMANDS_REMOVED, runs_island_command),
    (&LIVE_COMMAND_REMOVED, runs_live_command),
    (&ACADEMY_REMOVED, runs_academy_doctor),
    (&HEALTH_FRAMEWORK_VERSION, reads_probe_version),
];

/// Each rule a script matches, at every matching line that no
/// `rullst-upgrade: reviewed` marker covers; the rule of every covered line
/// is added to `reviewed`.
pub(super) fn script_findings(
    text: &str,
    reviewed: &mut Vec<&'static Rule>,
) -> Vec<(&'static Rule, usize)> {
    let lines: Vec<&str> = text.lines().collect();
    CHECKS
        .into_iter()
        .filter(|(_, matches)| line_of(text, matches).is_some())
        .flat_map(|(rule, matches)| {
            super::super::reviewed::unreviewed_lines(&lines, rule, matches, reviewed)
                .into_iter()
                .map(move |line| (rule, line))
        })
        .collect()
}

/// A script line running the Omni shell commands removed in 13.0.0-alpha.3.
fn runs_omni(line: &str) -> bool {
    line.contains("rullst omni") || line.contains("make:omni")
}

/// A script line running a command that 13.0.0-alpha.4 removed (`rullst ai`)
/// or changed (`rullst footprint`, `green` in alpha.4 and `footprint` again,
/// with other flags and report, since alpha.5), as a whole word.
pub(in super::super) fn runs_removed_cli_command(line: &str) -> bool {
    ["rullst footprint", "rullst ai"].iter().any(|command| {
        line.match_indices(command).any(|(index, _)| {
            line[index + command.len()..]
                .chars()
                .next()
                .is_none_or(|next| {
                    !(next.is_ascii_alphanumeric() || matches!(next, '-' | '_' | ':'))
                })
        })
    })
}

/// A script line running the self-updater removed in 13.0.0-alpha.4:
/// `rullst update check|verify|stage|install`, or `update guided` with its
/// CLI-installation flags.
pub(in super::super) fn runs_removed_update_command(line: &str) -> bool {
    ["check", "verify", "stage", "install"]
        .iter()
        .any(|command| line.contains(&format!("rullst update {command}")))
        || (line.contains("rullst update guided")
            && (line.contains("--scope") || line.contains("--root")))
}

/// Whether `line` passes `flag` as a whole word (`--nix`, not `--nixpkgs`).
fn has_flag(line: &str, flag: &str) -> bool {
    line.split(|character: char| character.is_whitespace() || character == '=')
        .any(|word| word == flag)
}

/// A script line running `deploy` with a platform target removed in
/// 13.0.0-alpha.4 (Fly.io, Railway or Render).
pub(in super::super) fn runs_removed_deploy_target(line: &str) -> bool {
    line.contains("rullst deploy")
        && ["fly", "railway", "render"].iter().any(|platform| {
            ["--platform ", "--platform=", "-p "]
                .iter()
                .any(|option| line.contains(&format!("{option}{platform}")))
        })
}

/// A script line running a generator removed in 13.0.0-alpha.4: Foundry,
/// `nixify`, Buildah, `make:grpc`, or `new --nix|--buildah`.
pub(in super::super) fn runs_removed_generator(line: &str) -> bool {
    [
        "rullst foundry:",
        "rullst nixify",
        "generate:buildah",
        "make:grpc",
    ]
    .iter()
    .any(|command| line.contains(command))
        || (line.contains("rullst new") && (has_flag(line, "--nix") || has_flag(line, "--buildah")))
}

/// A script line running `make:migration:auto`, which exits with status 1
/// since 13.0.0-alpha.4 when there is no SQLite database to compare.
pub(in super::super) fn runs_migration_auto(line: &str) -> bool {
    line.contains("make:migration:auto")
}

/// A script line passing a `--blueprint` that 13.0.0-alpha.4 moved to the
/// repository's examples (`lms`, `blog`, `portfolio`, `erp`), also as
/// `--blueprint=lms` or quoted, and on a continuation line of `new`.
pub(in super::super) fn passes_removed_blueprint(line: &str) -> bool {
    let words: Vec<&str> = line
        .split(|character: char| character.is_whitespace() || character == '=')
        .filter(|word| !word.is_empty())
        .collect();
    words.windows(2).any(|pair| {
        pair[0] == "--blueprint"
            && matches!(
                pair[1].trim_matches(['"', '\'']),
                "lms" | "blog" | "portfolio" | "erp"
            )
    })
}

/// Whether `line` runs the CLI command `command` as a whole word
/// (`make:live`, not `make:live-x` or `make:lively`).
fn runs_command(line: &str, command: &str) -> bool {
    line.match_indices(command).any(|(index, _)| {
        let before = line[..index].chars().next_back();
        let after = line[index + command.len()..].chars().next();
        let boundary = |character: Option<char>| {
            character.is_none_or(|character| {
                !(character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | ':'))
            })
        };
        boundary(before) && boundary(after)
    })
}

/// A script line running a Wasm island command removed in 13.0.0-alpha.5:
/// `make:island` or `build:client`.
pub(in super::super) fn runs_island_command(line: &str) -> bool {
    runs_command(line, "make:island") || runs_command(line, "build:client")
}

/// A script line running `make:live`, removed in 13.0.0-alpha.5.
pub(in super::super) fn runs_live_command(line: &str) -> bool {
    runs_command(line, "make:live")
}

/// A script line running `academy:doctor`, removed in 13.0.0-alpha.5.
pub(in super::super) fn runs_academy_doctor(line: &str) -> bool {
    runs_command(line, "academy:doctor")
}

/// Whether `raw` holds a literal version pin rather than an expression such as
/// `${{ inputs.version }}` or `$VAR`.
fn has_literal_version_value(raw: &str) -> bool {
    let before_comment = raw.split('#').next().unwrap_or("");
    let trimmed = before_comment
        .trim()
        .trim_matches(['"', '\''])
        .trim_start_matches(['=', '^', '~']);
    !trimmed.is_empty() && !trimmed.starts_with('$') && trimmed.as_bytes()[0].is_ascii_digit()
}

/// Whether a workflow line assigns or passes a pinned `cargo-rullst` version:
/// `RULLST_CLI_VERSION`, `cargo install cargo-rullst --version …`, or
/// `cargo-rullst@…`.
pub(in super::super) fn pins_cli_version(line: &str) -> bool {
    let trimmed = line.trim_start();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return false;
    }
    let key = "RULLST_CLI_VERSION";
    for (index, _) in line.match_indices(key) {
        let before = line[..index].chars().next_back();
        let boundary = before.is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'));
        if !boundary {
            continue;
        }
        let after = line[index + key.len()..].trim_start();
        if let Some(value) = after.strip_prefix(':').or_else(|| after.strip_prefix('='))
            && has_literal_version_value(value)
        {
            return true;
        }
    }
    if !line.contains("cargo-rullst") {
        return false;
    }
    for (index, _) in line.match_indices("cargo-rullst@") {
        let token = line[index + "cargo-rullst@".len()..]
            .split_whitespace()
            .next()
            .unwrap_or("");
        if has_literal_version_value(token) {
            return true;
        }
    }
    let parts: Vec<&str> = line.split_whitespace().collect();
    parts.iter().enumerate().any(|(i, part)| {
        let raw = if let Some(val) = part.strip_prefix("--version=") {
            Some(val)
        } else if *part == "--version" {
            parts.get(i + 1).copied()
        } else {
            None
        };
        raw.is_some_and(has_literal_version_value)
    })
}

/// Matching unreviewed lines in a GitHub workflow that pin a CLI version.
pub(in super::super) fn workflow_cli_pin_findings(
    text: &str,
    reviewed: &mut Vec<&'static Rule>,
) -> Vec<usize> {
    let lines: Vec<&str> = text.lines().collect();
    super::super::reviewed::unreviewed_lines(&lines, &WORKFLOW_CLI_PIN, pins_cli_version, reviewed)
}
