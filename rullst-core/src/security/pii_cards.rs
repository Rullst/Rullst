//! Card-like digit runs, and the identifiers whose digits are not one.
//!
//! A run is found without a checksum or a list of issuers, because long phone
//! numbers, bank accounts and national numbers are masked with it. Only the
//! text around a run can exempt it: the run lies in a UUID, in a hexadecimal
//! token or in the coordinates of an SVG shape.

use super::scan::is_asset_extension;

/// Fewest digits in a run masked as a payment card number.
const MIN_CARD_DIGITS: usize = 13;

/// Letters a long hexadecimal token holds before its digits are never read as
/// a card number: one more than a currency code (`4111111111111111CAD1500`).
const TOKEN_LETTERS: usize = 4;
/// Shortest hexadecimal token exempt whatever its digits are (an MD5 hash).
const LONG_TOKEN: usize = 32;
/// Length of the hash in `app.<hash>.css`, and the shortest token whose digits
/// are kept apart from a number written next to it.
const SHORT_TOKEN: usize = 16;
/// Longest whole number in an SVG shape; a printed card has groups of four.
const MAX_COORDINATE_DIGITS: usize = 3;

pub(in crate::security) const fn card_mask_count(digit_count: usize) -> Option<usize> {
    if digit_count >= MIN_CARD_DIGITS {
        Some(digit_count - 4)
    } else {
        None
    }
}

/// Returns the exclusive end and the digit count of the card-like run that
/// starts with the ASCII digit at `start`.
///
/// A run continues through ASCII digits separated by at most two consecutive
/// spaces or hyphens. It ends before any other character, after a third
/// consecutive separator, or at the end of input. Separators consumed after
/// the last digit belong to the run.
fn measure_digit_run(chars: &[char], start: usize) -> (usize, usize) {
    let mut end = start;
    let mut digits = 0;
    let mut separators = 0;
    while separators < 3 {
        let Some(&c) = chars.get(end) else {
            break;
        };
        if c.is_ascii_digit() {
            digits += 1;
            separators = 0;
        } else if c == ' ' || c == '-' {
            separators += 1;
        } else {
            break;
        }
        end += 1;
    }
    (end, digits)
}

/// Masks card-like digit runs in one linear pass.
///
/// An identifier ends a run, so its digits are neither masked nor counted
/// with the digits beside it. Every run, token and coordinate list is measured
/// once and the scan resumes after it.
#[cfg_attr(mutants, mutants::skip)]
pub(super) fn mask_card_numbers(chars: &mut [char]) {
    let mut context = Context::default();
    let mut start = 0;
    while let Some(&c) = chars.get(start) {
        if !c.is_ascii_digit() {
            start += 1;
            continue;
        }
        let (end, digits) = measure_digit_run(chars, start);
        start = if digits < MIN_CARD_DIGITS || context.is_shape(chars, start, end) {
            end
        } else {
            mask_run(chars, start, end, &mut context)
        };
    }
}

/// Masks the parts of the run `start..end` that no identifier covers and
/// returns where the scan resumes.
fn mask_run(chars: &mut [char], start: usize, end: usize, context: &mut Context) -> usize {
    let mut open = start;
    let mut index = start;
    while index < end {
        if !chars.get(index).is_some_and(char::is_ascii_hexdigit) {
            index += 1;
            continue;
        }
        let token = context.token_at(chars, index);
        // Always ahead of `index`, so that the loop ends.
        index = token.end.max(index.saturating_add(1)).min(end);
        if let Some((from, to)) = token.identifier(chars) {
            mask_digits(chars, open, from);
            open = to;
            index = index.max(to);
        }
    }
    mask_digits(chars, open, end);
    index.max(end)
}

/// Masks one run without identifiers: from 13 digits on, only the last four
/// stay visible. A longer run may be a card number with another number beside
/// it, which cannot be told apart, so both are masked.
fn mask_digits(chars: &mut [char], start: usize, end: usize) {
    let Some(run) = chars.get_mut(start..end) else {
        return;
    };
    let count = run.iter().filter(|c| c.is_ascii_digit()).count();
    if let Some(mask_count) = card_mask_count(count) {
        run.iter_mut()
            .filter(|c| c.is_ascii_digit())
            .take(mask_count)
            .for_each(|c| *c = '*');
    }
}

/// What was last read around a run, so that text with many runs in one token
/// or one coordinate list is read once.
#[derive(Default)]
struct Context {
    token: Token,
    shape_end: usize,
    in_shape: bool,
}

impl Context {
    /// The hexadecimal token at `index`, which holds a hexadecimal digit.
    fn token_at(&mut self, chars: &[char], index: usize) -> Token {
        if index >= self.token.end {
            self.token = Token::read(chars, index);
        }
        self.token
    }

    /// Whether the run `start..end` is part of the coordinates of an SVG path
    /// or point list, whose numbers are all short.
    fn is_shape(&mut self, chars: &[char], start: usize, end: usize) -> bool {
        let before = chars.get(..start).unwrap_or_default();
        let opening = before
            .iter()
            .enumerate()
            .skip(self.shape_end)
            .rev()
            .find(|(_, c)| !is_shape_char(**c));
        // The run starts with the decimals of a number, of which Rust prints
        // all that an `f64` needs. No phone number is written like that.
        let decimals = matches!(before, [.., '0'..='9', '.']);
        // Without one, this run continues the list the last one was in.
        if opening.is_some() || self.shape_end == 0 {
            let from = opening.map_or(0, |(index, _)| index + 1);
            self.in_shape = opens_shape(chars, from, if decimals { chars.len() } else { end });
        }
        self.shape_end = end;
        if !self.in_shape {
            return false;
        }
        let first_digits = if decimals {
            usize::MAX
        } else if before.last() == Some(&'.') {
            MIN_CARD_DIGITS - 1
        } else {
            MAX_COORDINATE_DIGITS
        };
        let mut numbers = chars
            .get(start..end)
            .unwrap_or_default()
            .split(|c| !c.is_ascii_digit())
            .map(<[char]>::len);
        numbers.next().is_some_and(|digits| digits <= first_digits)
            && numbers.all(|digits| digits <= MAX_COORDINATE_DIGITS)
    }
}

/// A character of SVG path data or of a list of points.
fn is_shape_char(c: char) -> bool {
    c.is_ascii_digit()
        || c.is_ascii_whitespace()
        || matches!(c, '-' | '+' | '.' | ',')
        || is_path_command(c)
}

fn is_path_command(c: char) -> bool {
    matches!(
        c.to_ascii_uppercase(),
        'M' | 'L' | 'H' | 'V' | 'C' | 'S' | 'Q' | 'T' | 'A' | 'Z'
    )
}

/// Whether the text from `from` is the value of a `points` or `d` attribute,
/// or a whole string or element that is path data, in which a command follows
/// a digit up to `end`.
///
/// Reads on to the next character of no shape only, so each part of a text is
/// read for one opening.
fn opens_shape(chars: &[char], from: usize, end: usize) -> bool {
    let before = chars.get(..from).unwrap_or_default();
    let Some(before) = before_opening(before) else {
        return false;
    };
    if is_attribute(before, "points") {
        return true;
    }
    let rest = chars.get(from..).unwrap_or_default();
    if !starts_with_a_move(rest) {
        return false;
    }
    let len = rest.iter().take_while(|c| is_shape_char(**c)).count();
    is_attribute(before, "d")
        || (matches!(
            rest.get(len),
            None | Some('"' | '\'' | '`' | '<' | '>' | '&' | '\\')
        ) && rest
            .get(..len.min(end + 1 - from))
            .unwrap_or_default()
            .windows(2)
            .any(|pair| pair[0].is_ascii_digit() && is_path_command(pair[1])))
}

/// The text before the quote or the `>` that ends `before`; the start of the
/// text counts as one. An escaped page writes it as an entity, and a page
/// that shows escaped text has the `&` of that entity escaped again.
fn before_opening(before: &[char]) -> Option<&[char]> {
    if let None | Some('"' | '\'' | '`' | '>') = before.last() {
        return Some(before.split_last().map_or(before, |(_, rest)| rest));
    }
    let rest = ["quot;", "#x27;", "gt;"]
        .iter()
        .find_map(|entity| strip_end(before, entity))?;
    let escapes = rest
        .rchunks(4)
        .take_while(|chars| chars.iter().copied().eq("amp;".chars()))
        .count();
    strip_end(rest.get(..rest.len() - escapes * 4)?, "&")
}

/// Whether path data starts here: an `M` and the two numbers of a point.
fn starts_with_a_move(text: &[char]) -> bool {
    let ['M' | 'm', point @ ..] = skip_spaces(text) else {
        return false;
    };
    after_number(skip_spaces(point)).is_some_and(|rest| {
        let rest = skip_spaces(rest);
        let rest = rest.strip_prefix(&[',']).unwrap_or(rest);
        after_number(skip_spaces(rest)).is_some()
    })
}

fn skip_spaces(text: &[char]) -> &[char] {
    let spaces = text.iter().take_while(|c| c.is_ascii_whitespace()).count();
    text.get(spaces..).unwrap_or_default()
}

/// The text after the number that `text` starts with.
fn after_number(text: &[char]) -> Option<&[char]> {
    let digits = |text: &[char]| text.iter().take_while(|c| c.is_ascii_digit()).count();
    let text = match text {
        ['-' | '+', rest @ ..] => rest,
        _ => text,
    };
    let whole = digits(text);
    let rest = text.get(whole..)?;
    let decimals = match rest {
        ['.', decimals @ ..] => digits(decimals),
        _ => 0,
    };
    match (whole, decimals) {
        (0, 0) => None,
        (_, 0) => Some(rest),
        _ => rest.get(decimals + 1..),
    }
}

/// Whether `before`, the text up to a quote, ends in `name=` or `name:`. In a
/// script a backslash may escape the quote.
fn is_attribute(before: &[char], name: &str) -> bool {
    let before = trim_end(before, |c| matches!(c, '\\' | ' '));
    let Some((&('=' | ':'), before)) = before.split_last() else {
        return false;
    };
    let before = trim_end(before, |c| c == ' ');
    strip_end(before, name).is_some_and(|before| {
        !before
            .last()
            .is_some_and(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ':'))
    })
}

fn trim_end(chars: &[char], trimmed: impl Fn(char) -> bool) -> &[char] {
    let kept = chars.iter().rposition(|c| !trimmed(*c));
    chars
        .get(..kept.map_or(0, |last| last + 1))
        .unwrap_or_default()
}

/// `chars` without the ASCII text `suffix`, if they end in it.
fn strip_end<'a>(chars: &'a [char], suffix: &str) -> Option<&'a [char]> {
    let (rest, end) = chars.split_at_checked(chars.len().checked_sub(suffix.len())?)?;
    end.iter().copied().eq(suffix.chars()).then_some(rest)
}

/// The longest stretch of ASCII hexadecimal digits around a position, without
/// a percent-escape before it. In a run of digits it may be a plain number.
#[derive(Clone, Copy, Default)]
struct Token {
    start: usize,
    end: usize,
    letters: usize,
    /// Alternating stretches of letters and of digits.
    stretches: usize,
    longest_digits: usize,
}

impl Token {
    fn read(chars: &[char], index: usize) -> Self {
        let (before, after) = chars.split_at(index.min(chars.len()));
        let is_hex = |c: &&char| c.is_ascii_hexdigit();
        let mut start = index - before.iter().rev().take_while(is_hex).count();
        let end = index + after.iter().take_while(is_hex).count();
        if before.get(..start).and_then(<[char]>::last) == Some(&'%') {
            start = (start + 2).min(end);
        }
        let mut token = Self {
            start,
            end,
            ..Self::default()
        };
        for stretch in token
            .text(chars)
            .chunk_by(|a, b| a.is_ascii_digit() == b.is_ascii_digit())
        {
            token.stretches += 1;
            if stretch.first().is_some_and(char::is_ascii_digit) {
                token.longest_digits = token.longest_digits.max(stretch.len());
            } else {
                token.letters += stretch.len();
            }
        }
        token
    }

    fn text<'a>(&self, chars: &'a [char]) -> &'a [char] {
        chars.get(self.start..self.end).unwrap_or_default()
    }

    /// The bounds of the identifier that this token is, or is a group of.
    fn identifier(&self, chars: &[char]) -> Option<(usize, usize)> {
        if let Some(uuid) = self.uuid(chars) {
            return Some(uuid);
        }
        (is_delimited(chars, self.start, self.end) && (self.is_hash() || self.is_asset_hash(chars)))
            .then_some((self.start, self.end))
    }

    /// Whether the token is a hash or a random key whatever its digits are,
    /// rather than a number with a word next to it. Its letters and digits
    /// alternate, which those of an IBAN (`DE89370400440532013000`) or of
    /// `CC4111111111111111` do not. If it holds a number as long as a card's,
    /// it must be longer than a card with an amount or a date added.
    fn is_hash(&self) -> bool {
        let len = self.end - self.start;
        if self.longest_digits < MIN_CARD_DIGITS {
            len >= SHORT_TOKEN && self.stretches >= 4
        } else {
            len >= LONG_TOKEN && self.stretches >= 3 && self.letters >= TOKEN_LETTERS
        }
    }

    /// Whether the token is the hash in `app.<hash>.css`, the name the server
    /// gives to a static file. Without a letter it may be a card number.
    fn is_asset_hash(&self, chars: &[char]) -> bool {
        let after = chars.get(self.end..).unwrap_or_default();
        self.end - self.start == SHORT_TOKEN
            && self.letters > 0
            && chars.get(..self.start).and_then(<[char]>::last) == Some(&'.')
            && matches!(after, ['.', extension @ ..] if is_asset_extension(extension))
    }

    /// The bounds of the UUID (8-4-4-4-12) that has this token as a group. No
    /// card is printed in these groups, so one without letters counts too.
    fn uuid(&self, chars: &[char]) -> Option<(usize, usize)> {
        const GROUPS: [(usize, usize); 5] = [(0, 8), (9, 4), (14, 4), (19, 4), (24, 12)];
        const UUID_LEN: usize = 36;
        let before = chars.get(..self.start).and_then(<[char]>::last);
        if before != Some(&'-') && chars.get(self.end) != Some(&'-') {
            return None;
        }
        GROUPS
            .into_iter()
            .filter(|(_, len)| self.end - self.start == *len)
            .filter_map(|(offset, _)| self.start.checked_sub(offset))
            .map(|start| (start, start + UUID_LEN))
            .find(|&(start, end)| {
                chars.get(start..end).is_some_and(|text| {
                    text.iter().enumerate().all(|(index, c)| match index {
                        8 | 13 | 18 | 23 => *c == '-',
                        _ => c.is_ascii_hexdigit(),
                    })
                }) && is_delimited(chars, start, end)
            })
    }
}

/// Whether no ASCII letter or digit touches `start..end`. The end of an escape
/// before it (`%2F`, `\n`) is not part of the text.
fn is_delimited(chars: &[char], start: usize, end: usize) -> bool {
    let before = chars.get(..start).unwrap_or_default();
    let escaped = matches!(before, [.., '%', _, _] | [.., '\\', 'n' | 'r' | 't']);
    (escaped || !before.last().is_some_and(char::is_ascii_alphanumeric))
        && !chars.get(end).is_some_and(char::is_ascii_alphanumeric)
}

#[cfg(test)]
#[path = "pii_cards_tests.rs"]
mod tests;
