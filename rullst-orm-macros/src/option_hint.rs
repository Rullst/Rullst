//! The error for an attribute option that a derive does not know: it names
//! the options that exist and, for a near miss, the likely one.

/// `#[orm(...)]` on the struct.
pub(crate) const ORM_MODEL_OPTIONS: &[&str] = &[
    "after_delete",
    "after_fetch",
    "after_save",
    "auditable",
    "backend",
    "before_delete",
    "before_save",
    "custom_from_row",
    "full_row_save",
    "global_scope",
    "policy",
    "searchable",
    "soft_delete",
    "table",
    "tenant",
    "tenant_column",
];

/// `#[orm(...)]` on a field.
pub(crate) const ORM_FIELD_OPTIONS: &[&str] = &[
    "belongs_to",
    "belongs_to_many",
    "cascade_soft_delete",
    "db_default",
    "embedding_for",
    "encrypted",
    "foreign_key",
    "has_many",
    "has_one",
    "hidden",
    "json",
    "local_key",
    "masked",
    "morph_many",
    "morph_name",
    "morph_one",
    "morph_to",
    "pivot_table",
    "rag_context",
    "related_key",
    "skip",
];

/// `#[sqlx(...)]` on a field.
pub(crate) const SQLX_FIELD_OPTIONS: &[&str] = &["default", "json", "skip"];

/// `#[nexus(...)]` on the struct.
pub(crate) const NEXUS_MODEL_OPTIONS: &[&str] =
    &["icon", "label", "primary_key", "table", "tenant"];

/// `#[nexus(...)]` on a field.
pub(crate) const NEXUS_FIELD_OPTIONS: &[&str] = &[
    "hidden",
    "kind",
    "label",
    "options",
    "primary_key",
    "readonly",
];

/// The values of `#[nexus(kind = "...")]`.
pub(crate) const NEXUS_FIELD_KINDS: &[&str] = &[
    "boolean",
    "date",
    "datetime",
    "datetime_utc",
    "email",
    "enum",
    "json",
    "number",
    "password",
    "text",
    "textarea",
    "time",
    "url",
];

/// ``unsupported ORM field option `db_defualt`; did you mean `db_default`?
/// Expected one of: …``. `what` names the attribute (`"ORM field option"`).
pub(crate) fn unsupported(what: &str, given: &str, known: &[&str]) -> String {
    let list = known
        .iter()
        .map(|option| format!("`{option}`"))
        .collect::<Vec<_>>()
        .join(", ");
    match closest(given, known) {
        Some(option) => {
            format!(
                "unsupported {what} `{given}`; did you mean `{option}`? Expected one of: {list}"
            )
        }
        None => format!("unsupported {what} `{given}`; expected one of: {list}"),
    }
}

/// The known option nearest to `given`, when it is close enough to be a typo:
/// at most two edits, and fewer than half of its letters. Of two equally near
/// options, the one with the same letters wins (`lable`: `label`, not `table`).
fn closest<'a>(given: &str, known: &[&'a str]) -> Option<&'a str> {
    let letters = |text: &str| {
        let mut letters: Vec<char> = text.chars().collect();
        letters.sort_unstable();
        letters
    };
    known
        .iter()
        .map(|option| (distance(given, option), *option))
        .filter(|(edits, option)| *edits <= 2 && edits * 2 < option.len())
        .min_by_key(|(edits, option)| (*edits, letters(given) != letters(option)))
        .map(|(_, option)| option)
}

/// Edits between two words: a letter added, removed or replaced, or two
/// neighbours swapped.
fn distance(left: &str, right: &str) -> usize {
    let left: Vec<char> = left.chars().collect();
    let right: Vec<char> = right.chars().collect();
    let mut rows = vec![(0..=right.len()).collect::<Vec<usize>>()];
    for (index, letter) in left.iter().enumerate() {
        let mut next = vec![index + 1];
        for (column, other) in right.iter().enumerate() {
            let mut edits = (rows[index][column] + usize::from(letter != other))
                .min(rows[index][column + 1] + 1)
                .min(next[column] + 1);
            if index > 0 && column > 0 && *letter == right[column - 1] && left[index - 1] == *other
            {
                edits = edits.min(rows[index - 1][column - 1] + 1);
            }
            next.push(edits);
        }
        rows.push(next);
    }
    rows[left.len()][right.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_near_miss_is_named_and_another_word_only_gets_the_list() {
        assert_eq!(
            unsupported("SQLx field option", "defualt", SQLX_FIELD_OPTIONS),
            "unsupported SQLx field option `defualt`; did you mean `default`? Expected one of: `default`, `json`, `skip`"
        );
        assert_eq!(
            unsupported("SQLx field option", "mystery", SQLX_FIELD_OPTIONS),
            "unsupported SQLx field option `mystery`; expected one of: `default`, `json`, `skip`"
        );
        for (given, expected) in [
            ("db_defualt", Some("db_default")),
            ("soft_delte", None),
            ("hiden", Some("hidden")),
            ("skp", Some("skip")),
            // Two edits of a four-letter word are another word.
            ("skxx", None),
            ("", None),
        ] {
            assert_eq!(closest(given, ORM_FIELD_OPTIONS), expected, "{given}");
        }
        // One edit of a three-letter word is still fewer than half of it.
        assert_eq!(closest("ulr", NEXUS_FIELD_KINDS), Some("url"));
        // `table` is one edit away too, but `lable` has the letters of `label`.
        assert_eq!(closest("lable", &["table", "label"]), Some("label"));
        assert_eq!(
            closest("soft_delte", ORM_MODEL_OPTIONS),
            Some("soft_delete")
        );
    }

    #[test]
    fn distance_counts_single_letter_edits() {
        for (left, right, edits) in [
            ("", "", 0),
            ("", "abc", 3),
            ("abc", "", 3),
            ("table", "table", 0),
            ("tabel", "table", 1),
            ("ab", "ba", 1),
            ("xab", "xba", 1),
            ("abc", "cab", 2),
            ("tables", "table", 1),
            ("kitten", "sitting", 3),
        ] {
            assert_eq!(distance(left, right), edits, "{left} {right}");
        }
    }

    /// Every listed option reaches its own arm of the parser, so the list
    /// names nothing that does not exist.
    #[test]
    fn every_listed_option_is_known_to_its_parser() {
        let error_of = |input: syn::DeriveInput, nexus: bool| {
            if nexus {
                crate::nexus::expand_nexus(&input).err()
            } else {
                crate::parser::parse(&input).err()
            }
            .map(|error| error.to_string())
            .unwrap_or_default()
        };
        let ident = |name: &str| syn::Ident::new(name, proc_macro2::Span::call_site());
        for (known, attribute, on_field, nexus) in [
            (ORM_MODEL_OPTIONS, "orm", false, false),
            (ORM_FIELD_OPTIONS, "orm", true, false),
            (SQLX_FIELD_OPTIONS, "sqlx", true, false),
            (NEXUS_MODEL_OPTIONS, "nexus", false, true),
            (NEXUS_FIELD_OPTIONS, "nexus", true, true),
        ] {
            let attribute = ident(attribute);
            let mut sorted = known.to_vec();
            sorted.sort_unstable();
            assert_eq!(sorted, known, "the list is sorted");
            for option in known.iter().chain(&["mystery"]) {
                let option_ident = ident(option);
                let input = if on_field {
                    syn::parse_quote! { struct A { id: i32, #[#attribute(#option_ident)] name: String } }
                } else {
                    syn::parse_quote! { #[#attribute(#option_ident)] struct A { id: i32, name: String } }
                };
                let error = error_of(input, nexus);
                assert_eq!(
                    error.starts_with("unsupported"),
                    *option == "mystery",
                    "#[{attribute}({option})]: {error}"
                );
            }
        }
        for kind in NEXUS_FIELD_KINDS.iter().chain(&["mystery"]) {
            let input = syn::parse_quote! {
                struct A { id: i32, #[nexus(kind = #kind)] name: String }
            };
            let error = error_of(input, true);
            assert_eq!(
                error.starts_with("unsupported"),
                *kind == "mystery",
                "{kind}: {error}"
            );
        }
    }
}
