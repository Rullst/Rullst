//! The `cargo rullst` command-line interface for Rullst applications.
//!
//! Install it as a Cargo subcommand. Name the exact version, the one this page
//! documents: Cargo never selects a prerelease on its own.
//!
//! ```text
//! cargo install cargo-rullst --version =<version> --locked
//! cargo rullst new my_app
//! ```
//!
//! `cargo rullst new` creates a project from the Blank, API or SaaS starter;
//! `cargo rullst --help` lists every command, and `cargo rullst` alone opens an
//! interactive home screen. The supported interface is the commands, their
//! flags and the versioned `--json` output described in the
//! [CLI reference](https://rullst.github.io/Rullst/book/cli_reference.html).
//! This library is the CLI's implementation, shared by its binaries and tests;
//! it is not documented as a framework API. Applications depend on the
//! [`rullst`](https://docs.rs/rullst) crate instead.
//!
//! # Reporting problems
//!
//! If this crate does not behave as documented, open an issue at
//! <https://github.com/Rullst/Rullst/issues/new/choose> with the Rullst version,
//! enabled features, platform and a minimal reproduction, without secrets or
//! private data. Report security vulnerabilities privately as described in
//! [`SECURITY.md`](https://github.com/Rullst/Rullst/blob/main/SECURITY.md),
//! never in a public issue.

#![cfg_attr(
    not(test),
    deny(
        clippy::expect_used,
        clippy::panic,
        clippy::todo,
        clippy::unimplemented,
        clippy::unreachable,
        clippy::unwrap_used
    )
)]

// The UI components `cargo rullst ui add` copies call `rullst::…`; their
// tests compile them against Core under that name.
#[cfg(test)]
extern crate rullst_core as rullst;

pub mod blueprints;
pub mod cli;
mod clock;
mod diff;
pub mod generators;
pub mod pkg;
mod term;
mod tour;
pub mod ui;
mod update;

#[cfg_attr(mutants, mutants::skip)]
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    // `std::env::args` panics on a non-Unicode argument; this reports it.
    let mut args = cli::runtime::unicode_arguments(std::env::args_os())?;

    // Cargo passes the subcommand name ("rullst") as the first argument to the binary.
    // When invoked directly as `rullst cli ...`, we also accept "cli" gracefully.
    if args.len() >= 2 && (args[1] == "rullst" || args[1] == "cli") {
        args.remove(1);
    }

    // Removed commands report their replacement before parsing, so that
    // their former arguments (`--help` included) reach the same report.
    if let Some(name) = args.get(1).filter(|name| cli::removed::is_removed(name)) {
        return Err(cli::removed::report(name));
    }

    // At most once a day, in an interactive terminal: announces a newer
    // cargo-rullst with its install command. Never installs anything.
    ui::trigger_background_update_check();

    if args.len() == 1 {
        ui::show_interactive_dashboard()?;
    } else {
        run_command(args)?;
        ui::update_check::print_pending_notice();
    }
    Ok(())
}

/// Parses and runs one command (everything except the home screen).
#[cfg_attr(mutants, mutants::skip)]
fn run_command(args: Vec<String>) -> Result<(), Box<dyn std::error::Error>> {
    // Unknown commands get "did you mean" suggestions and exit status 2.
    let matches = cli::runtime::parse(command(), args)?;
    if cli::runtime::run_extension(&matches)? {
        return Ok(());
    }
    cli::runtime::check_rullst_pin(&matches)?;
    if let Some(add) = matches.subcommand_matches("add") {
        generators::add::run(add)?;
    } else if let Some(name) = matches
        .subcommand_name()
        .filter(|name| cli::removed::is_removed(name))
    {
        // Reached only when a global flag precedes the subcommand.
        return Err(cli::removed::report(name));
    } else if let Some(footprint) = matches.subcommand_matches("footprint") {
        generators::footprint::run(footprint)?;
    } else if let Some(keygen) = matches.subcommand_matches("iot:keygen") {
        generators::iot_sign::run_keygen(keygen)?;
    } else if let Some(sign) = matches.subcommand_matches("iot:sign") {
        generators::iot_sign::run_sign(sign)?;
    } else if let Some(doctor) = matches.subcommand_matches("deploy:doctor") {
        generators::deploy_doctor::run(doctor)?;
    } else if let Some(api) = matches.subcommand_matches("generate:api") {
        generators::api_contract::run(api)?;
    } else if let Some(context) = matches.subcommand_matches("generate:ai-context") {
        generators::ai_context::run(context)?;
    } else if let Some(privacy) = matches.subcommand_matches("make:privacy") {
        generators::privacy::run(privacy)?;
        generators::ai_context::refresh_after_scaffold();
    } else if let Some(age_gate) = matches.subcommand_matches("make:age-gate") {
        generators::age_gate::run(age_gate)?;
        generators::ai_context::refresh_after_scaffold();
    } else if let Some(ui) = matches.subcommand_matches("ui") {
        generators::components::run(ui)?;
    } else if let Some(pwa) = matches.subcommand_matches("make:pwa") {
        generators::format_written::after(None, || generators::pwa::run(pwa))?;
    } else if let Some(oauth) = matches.subcommand_matches("make:oauth") {
        generators::migration::require_readable()?;
        let migrations = std::path::Path::new("src/migrations");
        let before = generators::migration::migration_files(migrations).unwrap_or_default();
        generators::format_written::after(None, || generators::oauth::run(oauth))?;
        generators::ai_context::refresh_after_scaffold();
        generators::migration::require_registered(&before)?;
    } else if let Some(update) = matches.subcommand_matches("update") {
        update::run(update)?;
    } else if let Some(tour) = matches.subcommand_matches("tour") {
        tour::run(tour)?;
    } else if let Some(new) = matches.subcommand_matches("new") {
        let cli = <cli::Cli as clap::FromArgMatches>::from_arg_matches(&matches)?;
        generators::project::run_new_command(&cli.command, new)?;
    } else {
        let cli = <cli::Cli as clap::FromArgMatches>::from_arg_matches(&matches)?;
        cli::run_cli_command(&cli.command)?;
    }
    cli::next_steps::print_after_success(&matches);
    Ok(())
}

/// The complete executable command tree, shared by parsing, the command
/// palette and shell completions.
pub(crate) fn command() -> clap::Command {
    // Extend executable commands without adding a variant to the v12 public
    // Commands enum, which downstream Rust callers may exhaustively match.
    let command = <cli::Cli as clap::CommandFactory>::command()
        .subcommand(update::command())
        .subcommand(generators::add::command())
        .subcommand(generators::components::command())
        .subcommand(generators::age_gate::command())
        .subcommand(generators::privacy::command())
        .subcommand(generators::pwa::command())
        .subcommand(generators::oauth::command())
        .subcommand(generators::api_contract::command())
        .subcommand(generators::deploy_doctor::command())
        .subcommand(generators::footprint::command())
        .subcommand(generators::iot_sign::keygen_command())
        .subcommand(generators::iot_sign::sign_command())
        .subcommands(cli::removed::commands())
        .subcommand(tour::command())
        // Extend executable syntax without changing the published v12 enum.
        .mut_subcommand("generate:ai-context", generators::ai_context::command)
        .mut_subcommand("new", generators::project::new_command);
    cli::runtime::extend(command)
}
