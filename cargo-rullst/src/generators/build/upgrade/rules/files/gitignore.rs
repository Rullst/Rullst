//! `V13-CARGO-LOCK-IGNORED`: the 12.0 CLI's `.gitignore` ignored the root
//! `Cargo.lock`, which v13 applications commit.

/// The 1-based lines of `.gitignore` patterns (`Cargo.lock`, `/Cargo.lock`,
/// `**/Cargo.lock`) that ignore the root `Cargo.lock`, read in order as Git
/// does: a later `!` pattern for it re-includes the file, so only the
/// patterns after the last such negation count.
pub(super) fn lock_ignoring_lines(text: &str) -> Vec<usize> {
    let mut ignoring = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let pattern = line.trim();
        let (negated, pattern) = match pattern.strip_prefix('!') {
            Some(pattern) => (true, pattern),
            None => (false, pattern),
        };
        if !matches!(pattern, "Cargo.lock" | "/Cargo.lock" | "**/Cargo.lock") {
            continue;
        }
        if negated {
            ignoring.clear();
        } else {
            ignoring.push(index + 1);
        }
    }
    ignoring
}
