//! Leaves the Rust a generator wrote as `cargo fmt` would, so a project that
//! passed `cargo fmt --check` still passes it right after the command.
//!
//! The files are compared before and after the generator. A new file is
//! formatted. A file the project already had is formatted only when it was
//! formatted before the command changed it: the application's own layout is
//! never rewritten around an inserted line.

use super::rustfmt::Batch;
use super::source_walk::rust_sources;
use colored::*;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Where generators write Rust.
const ROOTS: [&str; 2] = ["src", "tests"];

/// Runs `generator`, then formats the Rust it wrote. `output` is a directory
/// it also writes to, when the command line names one. A generator that fails
/// keeps its error and its files as they are.
pub(crate) fn after<T, E>(
    output: Option<&Path>,
    generator: impl FnOnce() -> Result<T, E>,
) -> Result<T, E> {
    let roots = ROOTS
        .iter()
        .map(Path::new)
        .chain(output)
        .collect::<Vec<_>>();
    let before = contents(&roots);
    let value = generator()?;
    let mut rustfmt = Batch::new();
    format_changed(&roots, &before, &mut rustfmt);
    if let Some(problem) = rustfmt.problem() {
        println!(
            "{}",
            format!(
                "⚠️ Some generated Rust was left unformatted: {problem}. Run `cargo fmt --all` before committing."
            )
            .yellow()
        );
    }
    Ok(value)
}

fn contents(roots: &[&Path]) -> BTreeMap<PathBuf, String> {
    roots
        .iter()
        .flat_map(|root| rust_sources(root).files)
        .filter_map(|path| fs::read_to_string(&path).ok().map(|text| (path, text)))
        .collect()
}

fn format_changed(roots: &[&Path], before: &BTreeMap<PathBuf, String>, rustfmt: &mut Batch) {
    for (path, written) in contents(roots) {
        match before.get(&path) {
            Some(old) if *old == written => continue,
            Some(old) if !old.trim().is_empty() && !rustfmt.is_formatted(old) => continue,
            _ => {}
        }
        let text = rustfmt.format(written.clone());
        if text != written
            && let Err(error) = fs::write(&path, text)
        {
            eprintln!(
                "{} was generated but could not be formatted: {error}",
                super::slash_path(&path)
            );
        }
    }
}

#[cfg(test)]
#[path = "format_written_tests.rs"]
mod tests;
