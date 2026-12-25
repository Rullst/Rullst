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

/// The lines of `text`, with the items of a `workflows:` list empty: they name
/// other workflows (`on: workflow_run:`) and run nothing.
fn lines_without_workflow_names(text: &str) -> Vec<&str> {
    let mut names = false;
    text.lines()
        .map(|line| {
            let content = line.trim();
            if content.is_empty() || content.starts_with('#') {
                return line;
            }
            if names && content.starts_with("- ") {
                return "";
            }
            names = content.split(" #").next().map(str::trim_end) == Some("workflows:");
            line
        })
        .collect()
}

/// Each rule a script matches, at every matching line that no
/// `rullst-upgrade: reviewed` marker covers; the rule of every covered line
/// is added to `reviewed`.
pub(super) fn script_findings(
    text: &str,
    reviewed: &mut Vec<&'static Rule>,
) -> Vec<(&'static Rule, usize)> {
    let lines = lines_without_workflow_names(text);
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
/// with other flags and report, since alpha.5), as a whole word, in a part of
/// the line that runs commands (see [`command_parts`]).
pub(in super::super) fn runs_removed_cli_command(line: &str) -> bool {
    command_parts(line).into_iter().any(|part| {
        ["rullst footprint", "rullst ai"].iter().any(|command| {
            part.match_indices(command).any(|(index, _)| {
                part[index + command.len()..]
                    .chars()
                    .next()
                    .is_none_or(|next| {
                        !(next.is_ascii_alphanumeric() || matches!(next, '-' | '_' | ':'))
                    })
            })
        })
    })
}

/// The parts of a script line that run commands: none for a comment line or
/// a YAML `name:` value; otherwise the text before a ` #` comment, split at
/// `&`, `|` and `;`, without a YAML `run:` key or a Makefile `@` prefix,
/// leaving out the parts that only print text with `echo` or `printf`.
fn command_parts(line: &str) -> Vec<&str> {
    let line = line.trim_start();
    let line = line.strip_prefix("- ").unwrap_or(line).trim_start();
    if line.starts_with('#') || line.starts_with("name:") {
        return Vec::new();
    }
    let code = line.split(" #").next().unwrap_or(line);
    code.split(['&', '|', ';'])
        .map(|part| {
            let part = part.trim_start();
            let part = part.strip_prefix("run:").unwrap_or(part).trim_start();
            part.strip_prefix('@').unwrap_or(part)
        })
        .filter(|part| !(part.starts_with("echo ") || part.starts_with("printf ")))
        .collect()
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

/// The literal version pin `raw` holds, without quotes, rather than an
/// expression such as `${{ inputs.version }}` or `$VAR`.
fn literal_version(raw: &str) -> Option<&str> {
    let before_comment = raw.split('#').next().unwrap_or("");
    let trimmed = before_comment.trim().trim_matches(['"', '\'']);
    trimmed
        .trim_start_matches(['=', '^', '~'])
        .as_bytes()
        .first()
        .is_some_and(u8::is_ascii_digit)
        .then_some(trimmed)
}

/// The literal `cargo-rullst` versions a workflow line pins:
/// `RULLST_CLI_VERSION`, `cargo install cargo-rullst --version …`, or
/// `cargo-rullst@…`.
pub(in super::super) fn cli_pins(line: &str) -> Vec<&str> {
    let mut pins = Vec::new();
    let trimmed = line.trim_start();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return pins;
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
            && let Some(version) = literal_version(value)
        {
            pins.push(version);
        }
    }
    if !line.contains("cargo-rullst") {
        return pins;
    }
    for (index, _) in line.match_indices("cargo-rullst@") {
        let token = line[index + "cargo-rullst@".len()..]
            .split_whitespace()
            .next()
            .unwrap_or("");
        pins.extend(literal_version(token));
    }
    let parts: Vec<&str> = line.split_whitespace().collect();
    for (i, part) in parts.iter().enumerate() {
        let raw = if let Some(val) = part.strip_prefix("--version=") {
            Some(val)
        } else if *part == "--version" {
            parts.get(i + 1).copied()
        } else {
            None
        };
        pins.extend(raw.and_then(literal_version));
    }
    pins
}

/// Whether a workflow line pins a `cargo-rullst` version other than exactly
/// `target` (`13.1.0`, `"13.1.0"` or `=13.1.0`); a line already pinned to
/// the target needs no update.
pub(in super::super) fn pins_other_cli_version(line: &str, target: &str) -> bool {
    cli_pins(line)
        .into_iter()
        .any(|pin| pin.strip_prefix('=').unwrap_or(pin) != target)
}

/// Matching unreviewed lines in a GitHub workflow that pin a CLI version
/// other than `target`.
pub(in super::super) fn workflow_cli_pin_findings(
    text: &str,
    target: &str,
    reviewed: &mut Vec<&'static Rule>,
) -> Vec<usize> {
    let lines: Vec<&str> = text.lines().collect();
    super::super::reviewed::unreviewed_lines(
        &lines,
        &WORKFLOW_CLI_PIN,
        |line| pins_other_cli_version(line, target),
        reviewed,
    )
}
