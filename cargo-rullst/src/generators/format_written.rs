//! Leaves the Rust a generator wrote as `cargo fmt` would, so a project that
//! passed `cargo fmt --check` still passes it right after the command.
//!
//! The files are compared before and after the generator. A new file is
//! formatted. A file the project already had is formatted only when it was
//! formatted before the command changed it: the application's own layout is
//! never rewritten around an inserted line. A file whose lines all ended with
//! CRLF keeps that ending.

use super::output_guard::write_output;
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
        let old = before.get(&path).map_or("", String::as_str);
        if old == written {
            continue;
        }
        // rustfmt reads LF and its output is compared as LF, because the
        // project's `newline_style` may make it print CRLF. The file keeps the
        // line ending it had; a new one has the ending rustfmt printed.
        let crlf = is_crlf(old);
        let mut text = with_lf(&written);
        if old.is_empty() {
            text = rustfmt.format(text);
        } else if old.trim().is_empty()
            || (crlf || !old.contains("\r\n")) && rustfmt.is_formatted(&with_lf(old))
        {
            text = with_lf(&rustfmt.format(text));
        } else if !crlf {
            continue;
        }
        if crlf {
            text = text.replace('\n', "\r\n");
        }
        // Atomic, so an interrupted command leaves the generated file whole.
        if text != written
            && let Err(error) = write_output(&path, text.as_bytes(), true)
        {
            eprintln!(
                "{} was generated but could not be formatted: {error}",
                super::slash_path(&path)
            );
        }
    }
}

/// Whether every line of `text` ends with CRLF.
pub(crate) fn is_crlf(text: &str) -> bool {
    let lines = text.matches('\n').count();
    lines > 0 && text.matches("\r\n").count() == lines
}

pub(crate) fn with_lf(text: &str) -> String {
    text.replace("\r\n", "\n")
}

#[cfg(test)]
#[path = "format_written_tests.rs"]
mod tests;
