//! Keeps the `PAGES` list of the generated smoke test (`src/security_tests.rs`,
//! written by `cargo rullst new` since 13.0.0-alpha.5) in step with the pages a
//! generator adds, so `cargo test` and `cargo rullst add browser-tests` check
//! them too.

/// The generated smoke test.
pub(crate) const FILE: &str = "src/security_tests.rs";
const LIST: &str = "const PAGES: &[(&str, u16)] = &[";

/// `source` with every `(path, status)` it does not list yet appended to its
/// `PAGES`; `None` when there is no such list or nothing is missing. A path
/// already listed keeps the status written there. A list on one line, as
/// rustfmt writes a short one, stays on one line.
pub(crate) fn with_pages(source: &str, pages: &[(&str, u16)]) -> Option<String> {
    let open = source.find(LIST)? + LIST.len();
    let close = open + source.get(open..)?.find("];")?;
    let list = source.get(open..close)?;
    let missing: Vec<String> = pages
        .iter()
        .filter(|(path, _)| !list.contains(&format!("(\"{path}\",")))
        .map(|(path, status)| format!("(\"{path}\", {status})"))
        .collect();
    if missing.is_empty() {
        return None;
    }
    let mut updated = source.to_owned();
    if list.ends_with('\n') {
        let lines: String = missing
            .iter()
            .map(|page| format!("    {page},\n"))
            .collect();
        updated.insert_str(close, &lines);
    } else {
        let listed = list.trim_end();
        let separator = match listed.chars().last() {
            None => "",
            Some(',') => " ",
            Some(_) => ", ",
        };
        updated.insert_str(
            open + listed.len(),
            &format!("{separator}{}", missing.join(", ")),
        );
    }
    Some(updated)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMOKE: &str = "const PAGES: &[(&str, u16)] = &[\n    (\"/\", 200),\n    (\"/dashboard\", 303),\n];\n\nfn other() {}\n";

    #[test]
    fn new_pages_are_appended_once_and_listed_ones_are_kept() {
        let updated = with_pages(SMOKE, &[("/offline", 200), ("/dashboard", 200)]).unwrap();
        assert_eq!(
            updated,
            "const PAGES: &[(&str, u16)] = &[\n    (\"/\", 200),\n    (\"/dashboard\", 303),\n    (\"/offline\", 200),\n];\n\nfn other() {}\n"
        );
        assert_eq!(with_pages(&updated, &[("/offline", 200)]), None);
        let two = with_pages(SMOKE, &[("/a", 303), ("/b", 200)]).unwrap();
        assert!(two.contains("(\"/dashboard\", 303),\n    (\"/a\", 303),\n    (\"/b\", 200),\n];"));
    }

    #[test]
    fn a_project_without_the_list_is_left_alone() {
        assert_eq!(with_pages("fn main() {}\n", &[("/offline", 200)]), None);
        assert_eq!(
            with_pages("const PAGES: &[(&str, u16)] = &[", &[("/x", 200)]),
            None
        );
        // A path that only starts like a listed one is still added.
        assert!(with_pages(SMOKE, &[("/dash", 303)]).is_some());
    }

    #[test]
    fn a_list_on_one_line_stays_on_one_line() {
        let short = "const PAGES: &[(&str, u16)] = &[(\"/\", 200), (\"/health\", 200)];\n";
        let updated = with_pages(short, &[("/offline", 200), ("/a", 303)]).unwrap();
        assert_eq!(
            updated,
            "const PAGES: &[(&str, u16)] = &[(\"/\", 200), (\"/health\", 200), (\"/offline\", 200), (\"/a\", 303)];\n"
        );
        assert_eq!(with_pages(&updated, &[("/health", 200), ("/a", 303)]), None);
        for (list, expected) in [
            ("&[];", "&[(\"/x\", 200)];"),
            ("&[(\"/\", 200),];", "&[(\"/\", 200), (\"/x\", 200)];"),
            ("&[(\"/\", 200) ];", "&[(\"/\", 200), (\"/x\", 200) ];"),
        ] {
            let source = format!("const PAGES: &[(&str, u16)] = {list}");
            assert_eq!(
                with_pages(&source, &[("/x", 200)]),
                Some(format!("const PAGES: &[(&str, u16)] = {expected}")),
                "{list}"
            );
        }
    }
}
