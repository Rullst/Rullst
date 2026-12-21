//! Constructs that could move where an image label closes.
//!
//! A bracket inside a code span, a math span, raw HTML or an autolink does
//! not close a label. Which of these a renderer recognises, and how it pairs
//! their delimiters, differs between renderers, so [`may_hold_bracket`] does
//! not pair anything: it asks whether a bracket lies anywhere such a
//! construct could reach. A `true` is sometimes unnecessary; a `false` means
//! no bracket is in reach. Rust code such as `Vec::<u8>` or `Box<dyn Fn()>`
//! inside `vec![...]` holds no bracket and stays clear.

/// `rest` starts at a backtick, a `$` or a `<`.
///
/// A span that a backtick or a `$` opens ends at another one, so it can hold
/// a bracket only if one lies before the last such character of the text.
/// A `<` construct ends at a `>`: the first one, unless a quoted attribute
/// value, a comment, a declaration or a processing instruction holds it, so
/// a quote or a bracket before that `>`, or a `<!` or `<?`, is in reach.
/// Without a later `>` the `<` is literal.
pub(super) fn may_hold_bracket(rest: &str) -> bool {
    let after = &rest[1..];
    if rest.starts_with('<') {
        return after.find('>').is_some_and(|close| {
            after.starts_with(['!', '?']) || after[..close].contains(['[', ']', '"', '\''])
        });
    }
    let delimiter = if rest.starts_with('$') { '$' } else { '`' };
    after
        .rfind(delimiter)
        .is_some_and(|last| after[..last].contains(['[', ']']))
}

pub(super) enum LabelEnd {
    /// Byte index of the closing `]`.
    At(usize),
    /// The label never closes.
    Open,
    /// Something in the label could hold a bracket and so move where the
    /// label closes.
    Unclear,
}

/// Uses one inline check; `true` once the budget is spent.
fn exhausted(budget: &mut usize) -> bool {
    match budget.checked_sub(1) {
        Some(left) => {
            *budget = left;
            false
        }
        None => true,
    }
}

/// Follows a label to its closing bracket, counting nested brackets.
///
/// The count is only right while every bracket is a bracket. It stops as
/// unclear at an escaped bracket or parenthesis (also the delimiters of
/// TeX-style math), at a backtick, `$` or `<` construct that could hold a
/// bracket, and at a nested `](` (also with white space before the `(`),
/// whose destination or title could.
pub(super) fn label_end(label: &str, budget: &mut usize) -> LabelEnd {
    let bytes = label.as_bytes();
    let mut depth = 0usize;
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            // Only the backslash is passed: the next byte is read as itself,
            // so an escaped backtick or `<` is still examined.
            b'\\' => {
                if matches!(bytes.get(index + 1), Some(b'[' | b']' | b'(' | b')')) {
                    return LabelEnd::Unclear;
                }
            }
            opener @ (b'`' | b'$' | b'<') => {
                if exhausted(budget) || may_hold_bracket(&label[index..]) {
                    return LabelEnd::Unclear;
                }
                index += bytes[index..]
                    .iter()
                    .take_while(|byte| **byte == opener)
                    .count();
                continue;
            }
            b'[' => depth += 1,
            b']' if depth == 0 => return LabelEnd::At(index),
            b']' => {
                // A nested `](`, also with white space before the `(`.
                if label[index + 1..]
                    .trim_start_matches(char::is_whitespace)
                    .starts_with('(')
                {
                    return LabelEnd::Unclear;
                }
                depth -= 1;
            }
            _ => {}
        }
        index += 1;
    }
    LabelEnd::Open
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_span_is_in_reach_of_a_bracket_only_before_its_last_delimiter() {
        assert!(may_hold_bracket("`]` rest"));
        assert!(may_hold_bracket("``a ` [b``"));
        assert!(may_hold_bracket("$ ] $ rest"));
        // Delimiters are not paired: any later one counts.
        assert!(may_hold_bracket("` ] ``"));
        assert!(!may_hold_bracket("`a` ] rest"));
        assert!(!may_hold_bracket("$a$ ] rest"));
        assert!(!may_hold_bracket("` ] no other delimiter"));
        assert!(!may_hold_bracket("$ ] and a ` but no other dollar"));
        assert!(!may_hold_bracket("``` ] a run alone"));
    }

    #[test]
    fn rust_generics_hold_no_bracket() {
        for rest in [
            "<u8>::new()]",
            "<dyn fn()>]",
            "<string, u32>::new()]",
            "< b]",
            "<t as x>]",
            "<!-- never closed ]",
        ] {
            assert!(!may_hold_bracket(rest), "{rest:?}");
        }
    }

    #[test]
    fn constructs_that_may_hold_a_bracket_are_reported() {
        for rest in [
            "<b]>",
            "<b[>",
            "<a title=\"x\"> ]",
            "<a b='x'> ]",
            "<!-- > ] -->",
            "<?x > ] ?>",
            "<http://a]b>",
        ] {
            assert!(may_hold_bracket(rest), "{rest:?}");
        }
    }
}
