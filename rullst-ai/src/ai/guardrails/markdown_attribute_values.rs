//! What an attribute with its `=` in a text does by its name and value: the
//! judgement `markdown_attributes.rs` makes of each one it finds.

use super::html_images::{MAX_SWEPT_VALUE_BYTES, is_space, local_source, swept_value};
use super::markdown_decode::decode_html;

/// What a `style` value with a function holds when it could load something:
/// the name of a function that takes an address, or an escape or comment
/// that could hide one.
const STYLE_LOADS: [&str; 5] = ["url", "image", "src", "\\", "/*"];

/// Longest name read as an attribute's where a list may join it from parts;
/// the longest event name browsers know has 34.
pub(super) const MAX_NAME_BYTES: usize = 48;

/// Starts of the names that a script library on the page reads as code or
/// as a request.
const LIBRARY_PREFIXES: [&str; 10] = [
    "@", ":", "x-", "hx-", "data-hx-", "v-", "ng-", "data-ng-", "sse-", "ws-",
];

pub(super) fn is_white(character: char) -> bool {
    u8::try_from(character).is_ok_and(is_space)
}

/// What stands around an `=`.
pub(super) struct Attribute<'t> {
    /// The text before it, without white space at the end.
    pub(super) before: &'t str,
    /// The text after it.
    pub(super) after: &'t str,
    /// It stands in a list in braces.
    pub(super) list: bool,
    /// A name can start after any mark there, not only after white space or
    /// a mark that ends a value.
    pub(super) apart: bool,
}

impl<'t> Attribute<'t> {
    /// The end of the text before the `=` for which `part` holds.
    fn name(&self, part: impl Fn(char) -> bool) -> &'t str {
        let before = self.before;
        before.rsplit(|c| !part(c)).next().unwrap_or_default()
    }

    /// Whether the value could stay open where the construct ends: it opens
    /// with a `'`, or nothing stands before the end, so the quote the
    /// renderer writes there opens it.
    pub(super) fn stays_open(&self) -> bool {
        let value = self.after.trim_start_matches([' ', '\t', '\u{b}', '\u{c}']);
        value.is_empty() || value.starts_with(['\'', ')', ']', '|', '>', '\n'])
    }

    /// Whether the attribute loads a remote address or runs a script, or,
    /// when its value `stays_open`, could with what follows it. The bytes of
    /// the value are taken from `budget`.
    pub(super) fn loads(&self, stays_open: bool, budget: &mut usize) -> bool {
        let is_part = |c: char| c.is_ascii_alphanumeric() || "-_.:@".contains(c);
        let name = self
            .name(|c| c.is_ascii_alphanumeric() || (!self.apart && matches!(c, '-' | '_' | '.')))
            .trim_start_matches(|c: char| !c.is_ascii_alphabetic());
        // A library may read a name with brackets in it, too.
        let bracketed = self.name(|c| is_part(c) || matches!(c, '[' | ']'));
        // And one with any other character that does not end it. Behind a `/`
        // outside braces that is a part of an address, such as `/@name?a=b`.
        let whole = self.name(|c| !is_white(c) && !"\"'/=<>{}".contains(c));
        let ahead = &self.before[..self.before.len() - whole.len()];
        let in_address = !self.list && ahead.ends_with('/');
        self.starts_library_name(self.name(is_part))
            || self.starts_library_name(bracketed)
            || (!in_address && self.starts_library_name(whole))
            || self.loads_as(Loads::by_name(name), stays_open, false, budget)
            || (self.list && self.loads_joined(stays_open, budget))
    }

    /// Whether `written`, the end of the text before the `=`, is a name that
    /// starts there and that a script library reads.
    fn starts_library_name(&self, written: &str) -> bool {
        let ahead = &self.before[..self.before.len() - written.len()];
        let is_break = |c| is_white(c) || matches!(c, '"' | '\'' | '/');
        // The `:~:text=` of an address is no name.
        let is_name = if self.apart {
            !ahead.ends_with('~')
        } else {
            ahead.is_empty() || ahead.ends_with(is_break)
        };
        is_name && self.is_library_name(written, ahead.ends_with('{'))
    }

    /// [`Self::loads`] for a list whose reader drops marks inside a name.
    fn loads_joined(&self, stays_open: bool, budget: &mut usize) -> bool {
        let marks = |c| is_white(c) || matches!(c, '"' | '\'' | '/' | '>');
        // What stands after the brace or the last `=`.
        let start = self.before.rfind(['=', '{']).map_or(0, |mark| mark + 1);
        let key = &self.before[start..];
        if !key.contains(marks) {
            return false;
        }
        // The parts of the key without those marks, where in them a name can
        // start (at the brace or after white space), and how many `"` stand
        // before. The first and the last count are kept for each place, so
        // no part is read more than a fixed number of times.
        let mut joined = String::with_capacity(key.len());
        let mut starts: Vec<(usize, usize)> = Vec::new();
        if self.before[..start].ends_with('{') {
            starts.push((0, 0));
        }
        let mut quotes = 0;
        for character in key.chars() {
            quotes += usize::from(character == '"');
            if is_white(character) {
                // A space ends a name unless it stands in quotes.
                if character == ' ' && quotes == 0 {
                    starts.clear();
                }
                let place = joined.len();
                if starts.iter().rev().take(2).filter(|s| s.0 == place).count() == 2 {
                    starts.pop();
                }
                starts.push((place, quotes));
            } else if !marks(character) {
                joined.push(character);
            }
        }
        starts.into_iter().any(|(start, before)| {
            let name = joined.get(start..).unwrap_or_default();
            // The `:` a list may start with is not part of the name.
            let plain = if start == 0 {
                name.trim_start_matches(':')
            } else {
                name
            };
            let loads = if plain.len() > MAX_NAME_BYTES {
                None
            } else {
                Loads::by_name(plain)
            };
            self.is_library_name(name, start == 0)
                || self.loads_as(loads, stays_open, quotes > before, budget)
        })
    }

    /// Whether an attribute that `loads` does. A `"` in its name makes it
    /// `unclear` which braces of its value are quoted.
    fn loads_as(
        &self,
        loads: Option<Loads>,
        stays_open: bool,
        unclear: bool,
        budget: &mut usize,
    ) -> bool {
        let loads = match loads {
            None => return false,
            Some(Loads::ListAddress) if !self.list => return false,
            Some(Loads::Script) => return true,
            // A quote may still end the value before anything loads, but
            // what it takes in is not known here.
            Some(_) if stays_open => return true,
            Some(loads) => loads,
        };
        let judge = |value: &str| match loads {
            Loads::Style => loads_style(value),
            Loads::Addresses => !local_source(value),
            _ => !local_source(value) && !is_code(value),
        };
        let rest = self.after.trim_start_matches(is_white);
        let value = match rest.bytes().next() {
            Some(quote @ (b'"' | b'\'')) => swept_value(&rest[1..], |byte| byte == quote),
            _ => swept_value(rest, |byte| is_space(byte) || byte == b'>'),
        };
        *budget = budget.saturating_sub(value.map_or(MAX_SWEPT_VALUE_BYTES, str::len));
        if value.is_none_or(judge) {
            return true;
        }
        if !self.list {
            return false;
        }
        // A reader of lists may drop the quotes, and read a value that takes
        // several words and lines, and a brace in them.
        let Some(value) = list_value(rest, unclear) else {
            return true;
        };
        *budget = budget.saturating_sub(value.len());
        let value = value.replace(['"', '\''], "");
        match loads {
            Loads::Style | Loads::Addresses => judge(&value),
            _ => value.split_whitespace().next().is_some_and(judge),
        }
    }

    /// Whether a script library on the page reads the attribute `name`, which
    /// may be the `first` of a list.
    fn is_library_name(&self, name: &str, first: bool) -> bool {
        if name == "_" {
            return self.after.starts_with(['"', '\'']);
        }
        if name.starts_with("::") {
            return false;
        }
        // A list may start with a `:` that is not part of the name. A library
        // that takes it for one reads the value as code, which words are not.
        if first
            && let Some(name) = name.strip_prefix(':')
            && self.is_words()
        {
            return self.is_library_name(name, false);
        }
        LIBRARY_PREFIXES
            .iter()
            .any(|prefix| name.len() > prefix.len() && name.starts_with(prefix))
    }

    /// Whether the value of an attribute in a list is one or more words.
    fn is_words(&self) -> bool {
        let is_word = |c: char| c.is_ascii_alphanumeric() || "'-_%".contains(c);
        let rest = match self.after.strip_prefix('"') {
            Some(value) => value
                .trim_start_matches(|c| c == ' ' || is_word(c))
                .strip_prefix('"'),
            None => Some(self.after.trim_start_matches(is_word)),
        };
        rest.is_some_and(|rest| rest.starts_with([' ', '}']))
    }
}

/// What an attribute does by its name.
#[derive(Clone, Copy)]
enum Loads {
    /// It runs its value.
    Script,
    /// It reads its value as CSS.
    Style,
    /// It loads the addresses of its value.
    Addresses,
    /// It loads its value.
    Address,
    /// It loads its value where a renderer writes an image from a list.
    ListAddress,
}

impl Loads {
    fn by_name(name: &str) -> Option<Self> {
        match name {
            "srcdoc" => Some(Self::Script),
            "style" => Some(Self::Style),
            "srcset" | "imagesrcset" => Some(Self::Addresses),
            "src" | "background" | "poster" => Some(Self::Address),
            "href" => Some(Self::ListAddress),
            // Event names are letters; the shortest have five (`oncut`).
            // `oneof` is none, but common in code.
            "oneof" => None,
            _ => name
                .strip_prefix("on")
                .filter(|event| event.len() > 2 && event.bytes().all(|b| b.is_ascii_lowercase()))
                .map(|_| Self::Script),
        }
    }
}

/// `rest` up to a `}` that no `"` or `\` before it quotes, or to the end of
/// the paragraph; `None` when that is more than [`MAX_SWEPT_VALUE_BYTES`] away.
/// Where it is `unclear` which braces are quoted, none ends it.
fn list_value(rest: &str, unclear: bool) -> Option<&str> {
    let mut quoted = false;
    let mut before = b' ';
    swept_value(rest, |byte| {
        quoted ^= byte == b'"' && before != b'\\';
        let ends = (byte == b'}' && before != b'\\' && !quoted && !unclear)
            || (byte == b'\n' && before == b'\n');
        before = byte;
        ends
    })
}

pub(super) fn loads_style(value: &str) -> bool {
    decode_html(value).is_none_or(|value| {
        value.contains('(') && STYLE_LOADS.iter().any(|part| value.contains(part))
    })
}

/// Whether one address could only be code: an expression in braces, or a
/// path such as `file::open`. A browser reads neither as an address with an
/// authority.
fn is_code(value: &str) -> bool {
    value.starts_with('{')
        || value
            .split_once("::")
            .is_some_and(|(head, _)| head.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
}

#[cfg(test)]
#[path = "markdown_attribute_values_tests.rs"]
mod tests;
