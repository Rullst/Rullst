//! Whether what stands between the parentheses after `sleep`, `benchmark` or
//! `load_file` is prose ("sleep (7 to 9 hours)") rather than the argument of
//! a call.
//!
//! The argument must be made of pieces that prose has: words, numbers with or
//! without a unit, currency, joiners and sentence punctuation. One unknown
//! piece makes it a call, unless two values side by side came before it
//! ("only with `--bench`"): no server parses that, whatever follows.
//!
//! Such an argument is prose when it also holds something no server parses
//! (its [`Piece::Proof`]): two values side by side ("see below", "5
//! minutes"), an operator with nothing on one side ("8+"), a mark that is no
//! SQL here, or a number of arguments the function does not take. A range that
//! rises ("6-8") is prose too, because no server waits for a negative time.
//!
//! What remains without a number is words that SQL could read as columns
//! ("sleep (well)"); the text before the call decides those (the `clause`
//! module). A number with something glued to it ("8h", "5º", "6–8") and an
//! amount ("$5") are such words: MySQL and MariaDB take them as names.

use super::separators::dropped_number;

/// What an argument is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reading {
    Prose,
    /// Only words, which may be columns.
    Words,
    Call,
}

/// What follows the bytes of an argument that [`read`] is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Rest {
    /// Nothing that matters: the argument, or what decides it, was read.
    Read,
    /// More that is not going to be read.
    Cut,
    /// More that the caller reads unless this is [`Reading::Prose`] already,
    /// whatever follows.
    Unread,
}

/// A piece of an argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Piece {
    /// A word that SQL can only read as a name.
    Word,
    /// A value without a table (`true`, `current_user`).
    Literal,
    Number,
    /// A value that the next piece may belong to: "8+", "80%", "e.g.".
    Open,
    /// A keyword between values that is also common English ("or", "in").
    Infix,
    /// One that stands before a value, or after one ("not", "all", "end").
    Common,
    /// A keyword that lets values stand side by side in a valid expression,
    /// or that prose hardly has.
    Rare,
    /// `-`, `/`, `&` or `~`.
    Joiner,
    /// `+`, which computes a value: with one, words alone are no prose where
    /// the call is complete.
    Plus,
    Comma,
    /// What no server parses where it stands.
    Proof,
    Close,
    Unknown,
}

const INFIX: &[&[u8]] = &[
    b"and", b"as", b"between", b"else", b"from", b"in", b"is", b"like", b"or", b"then", b"when",
];

const COMMON: &[&[u8]] = &[b"all", b"any", b"end", b"not", b"some"];

const RARE: &[&[u8]] = &[
    b"binary",
    b"case",
    b"collate",
    b"distinct",
    b"div",
    b"escape",
    b"exists",
    b"interval",
    b"member",
    b"mod",
    b"regexp",
    b"rlike",
    b"select",
    b"sounds",
    b"using",
    b"value",
    b"xor",
];

pub(super) const LITERALS: &[&[u8]] = &[
    b"true",
    b"false",
    b"null",
    b"current_date",
    b"current_role",
    b"current_time",
    b"current_timestamp",
    b"current_user",
    b"localtime",
    b"localtimestamp",
    b"utc_date",
    b"utc_time",
    b"utc_timestamp",
];

/// What follows the apostrophe of a contraction or a genitive.
const CONTRACTIONS: &[&[u8]] = &[b"t", b"s", b"re", b"ll", b"ve", b"m", b"d"];

/// What one argument of the call has held so far.
#[derive(Clone, Copy, Default)]
struct Held {
    pieces: usize,
    words: bool,
    literals: bool,
    numbers: usize,
    /// The numbers of a range, while the argument holds nothing else.
    range: [Option<f64>; 2],
}

impl Held {
    fn only_words(self) -> bool {
        self.words && !self.literals && self.numbers == 0
    }

    /// One number that `benchmark` runs in no measurable time.
    fn small_number(self) -> bool {
        self.pieces == 1 && matches!(self.range, [Some(number), None] if number < 100_000.0)
    }

    fn one_number(self) -> bool {
        self.pieces == 1 && self.numbers == 1
    }

    fn rises(self) -> bool {
        self.pieces == 3 && matches!(self.range, [Some(low), Some(high)] if low < high)
    }

    fn add(&mut self, piece: Piece, text: &[u8]) {
        match piece {
            Piece::Number => {
                let number = std::str::from_utf8(text)
                    .ok()
                    .and_then(|text| text.parse().ok());
                match (self.pieces, self.range) {
                    (0, _) => self.range[0] = number,
                    (2, [Some(_), None]) => self.range[1] = number,
                    _ => self.range = [None; 2],
                }
                self.numbers += 1;
            }
            Piece::Joiner if text == b"-" => {}
            _ => self.range = [None; 2],
        }
        self.words |= matches!(
            piece,
            Piece::Word | Piece::Open | Piece::Infix | Piece::Common | Piece::Rare
        );
        self.literals |= piece == Piece::Literal;
        self.pieces += 1;
    }
}

/// How the text after an opening parenthesis reads, with each run of
/// separators as one space. `benchmark` takes two arguments, the other functions one.
pub(super) fn read(argument: &[u8], after: Rest, benchmark: bool) -> Reading {
    let (cut, unread) = (after != Rest::Read, after == Rest::Unread);
    let mut rest = argument;
    let mut before = None;
    let mut proof = false;
    let mut side_by_side = false;
    let mut rare = false;
    let mut plus = false;
    let mut number_sign = false;
    let mut first = None;
    let mut commas = 0_usize;
    let mut held = Held::default();
    loop {
        rest = rest.strip_prefix(b" ").unwrap_or(rest);
        let (piece, length) = piece(rest, before);
        let (read, tail) = rest.split_at(length.min(rest.len()));
        if cut && tail.is_empty() {
            // The last piece may go on behind the cut.
            return if proof && !rare && !unread {
                Reading::Prose
            } else {
                Reading::Call
            };
        }
        // Nothing valid starts with these, whatever follows.
        if piece == Piece::Proof && before.is_none() && matches!(read, b"[" | b"*")
            || matches!(read, b"://" | b"::")
        {
            return Reading::Prose;
        }
        let open = matches!(
            before,
            None | Some(Piece::Open | Piece::Infix | Piece::Joiner | Piece::Plus | Piece::Comma)
        );
        match piece {
            Piece::Unknown => return Reading::Call,
            Piece::Close => {
                proof |= open;
                break;
            }
            Piece::Comma => {
                proof |= open || !benchmark || commas > 0;
                commas += 1;
                first = first.or(Some(held));
                held = Held::default();
            }
            Piece::Proof => {
                proof = true;
                number_sign |= read == b"#";
            }
            Piece::Word | Piece::Literal | Piece::Number | Piece::Open => {
                side_by_side |=
                    matches!(before, Some(Piece::Word | Piece::Literal | Piece::Number));
                // Only a keyword before two values can join them.
                if side_by_side && !rare {
                    return Reading::Prose;
                }
            }
            // "C++ and Rust"
            Piece::Infix => proof |= matches!(before, None | Some(Piece::Plus)),
            // To MySQL a comment that hides the `+` may start at the `#`.
            Piece::Plus if number_sign => return Reading::Call,
            Piece::Plus => plus = true,
            Piece::Rare => rare = true,
            Piece::Common | Piece::Joiner => {}
        }
        if piece != Piece::Comma {
            held.add(piece, read);
        }
        before = Some(piece);
        rest = tail;
    }
    let words = held.only_words() && first.is_none_or(Held::only_words);
    if proof && !rare {
        Reading::Prose
    } else if plus && !(benchmark && commas == 0) {
        Reading::Call
    } else if words {
        if !benchmark && digits_like_a_number(argument) {
            Reading::Call
        } else {
            Reading::Words
        }
    } else if rare {
        Reading::Call
    } else {
        let harmless = match first {
            // One argument is too few.
            None => benchmark || held.rises(),
            // The second one may be a column that costs a lot to compute.
            Some(count) if count.small_number() && held.only_words() => return Reading::Words,
            Some(count) => count.small_number() && held.one_number(),
        };
        if harmless {
            Reading::Prose
        } else {
            Reading::Call
        }
    }
}

/// One name of digits and the letters of a hexadecimal number ("3d", "10x"),
/// which is refused like a number, whatever stands before the call.
fn digits_like_a_number(argument: &[u8]) -> bool {
    let argument = argument.strip_prefix(b" ").unwrap_or(argument);
    let length = count(argument, |byte| {
        byte.is_ascii_hexdigit() || matches!(byte, b'.' | b'x')
    });
    let (name, rest) = argument.split_at(length);
    name.first().is_some_and(u8::is_ascii_digit)
        && rest.strip_prefix(b" ").unwrap_or(rest).starts_with(b")")
}

/// The piece at the start of `text`, which follows `before`, and its length.
fn piece(text: &[u8], before: Option<Piece>) -> (Piece, usize) {
    let behind_value = matches!(before, Some(Piece::Word | Piece::Literal | Piece::Number));
    match text {
        [] | [b')', ..] => (Piece::Close, 1),
        [b',', ..] => (Piece::Comma, 1),
        [b':', b'/', b'/', ..] => (Piece::Proof, 3),
        [b':', b':', ..] => (Piece::Proof, 2),
        // A parameter of a prepared statement, but not behind a value.
        [b'?', ..] if !behind_value => (Piece::Word, 1),
        [b':' | b';' | b'?' | b'[' | b']' | b'#', ..] => (Piece::Proof, 1),
        [b'!', next, ..] if behind_value && *next != b'=' => (Piece::Proof, 1),
        [b'<' | b'>', b'0'..=b'9' | b' ', ..] if before.is_none() => (Piece::Proof, 1),
        [b'/' | b'&', ..] if before.is_none() => (Piece::Proof, 1),
        // "(*sigh*)", but `(*/` ends a comment.
        [b'*', next, ..] if before.is_none() && *next != b'/' => (Piece::Proof, 1),
        [b'.', b'.' | b')', ..] => (Piece::Proof, count(text, |byte| byte == b'.')),
        [b'-' | b'/' | b'&' | b'~', ..] => (Piece::Joiner, 1),
        [b'+', ..] => (Piece::Plus, 1),
        [b'$', b'0'..=b'9', ..] => word(text),
        [b'$', ..] => (Piece::Unknown, 1),
        [b'0'..=b'9', ..] | [b'.', b'0'..=b'9', ..] => number(text),
        [first, ..] if is_name_byte(*first) => word(text),
        _ => (Piece::Unknown, 1),
    }
}

fn count(text: &[u8], include: impl Fn(u8) -> bool) -> usize {
    text.iter().take_while(|byte| include(**byte)).count()
}

fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$') || !byte.is_ascii()
}

/// A number, read as a server reads it, with what is glued to it.
fn number(text: &[u8]) -> (Piece, usize) {
    let digits = count(text, |byte| byte.is_ascii_digit() || byte == b'.');
    let (number, rest) = text.split_at(digits);
    let points = number.iter().filter(|byte| **byte == b'.').count();
    let unit = &rest[..count(rest, is_name_byte)];
    let length = digits + unit.len();
    let name = |kind| {
        if points == 0 {
            word(text)
        } else {
            (kind, length)
        }
    };
    if unit.is_empty() {
        return match rest.first() {
            _ if points > 1 => (Piece::Proof, length),
            Some(b'+' | b'%') => (Piece::Open, length + 1),
            _ => (Piece::Number, length),
        };
    }
    // `6–8`, `5º`: names, also with a digit first.
    if !unit[0].is_ascii() {
        return name(Piece::Word);
    }
    if dropped_number(text, 0).is_some() {
        return (Piece::Unknown, length);
    }
    let letters = count(unit, |byte| byte.is_ascii_alphabetic());
    let (letters_only, tail) = unit.split_at(letters);
    let unit_like = (1..=8).contains(&letters)
        && !keyword(letters_only)
        && tail.len() <= 2
        && tail.iter().all(u8::is_ascii_digit);
    // `1e6`, `1e-6`, `0xff` and `0b11` are numbers.
    let notation = matches!(unit, [b'e', b'0'..=b'9', ..])
        || (unit == b"e" && matches!(rest.get(1), Some(b'+' | b'-')))
        || (number == b"0" && matches!(unit[0], b'x' | b'b'));
    if unit_like && !notation {
        name(Piece::Word)
    } else {
        (Piece::Unknown, length)
    }
}

/// `t. 12a` is a column.
fn name_after_digits(text: &[u8]) -> bool {
    text.get(count(text, |byte| byte.is_ascii_digit()))
        .is_some_and(|byte| is_name_byte(*byte))
}

fn keyword(name: &[u8]) -> bool {
    [INFIX, COMMON, RARE, LITERALS]
        .iter()
        .any(|words| words.contains(&name))
}

/// A word: a name with its qualifiers ("config.toml"), a contraction
/// ("don't") or a currency ("r$", "$5").
fn word(text: &[u8]) -> (Piece, usize) {
    let mut length = count(text, is_name_byte);
    let name = &text[..length];
    let rest = &text[length..];
    let kind = [
        (INFIX, Piece::Infix),
        (COMMON, Piece::Common),
        (RARE, Piece::Rare),
        (LITERALS, Piece::Literal),
    ]
    .into_iter()
    .find(|(words, _)| words.contains(&name))
    .map_or(Piece::Word, |(_, kind)| kind);
    match rest {
        [b'\'', tail @ ..] => {
            let end = count(tail, is_name_byte);
            if kind == Piece::Word
                && name.len() > 1
                && name[0] != b'_'
                && CONTRACTIONS.contains(&&tail[..end])
            {
                (kind, length + 1 + end)
            } else if name.len() == 1 && !matches!(name, b"n" | b"x" | b"b") && end > 0 {
                // "i'm", "d'agua".
                (Piece::Proof, length + 1 + end)
            } else {
                // A literal such as `x'2f'`, or a quotation.
                (Piece::Unknown, length)
            }
        }
        [b'"', ..] => (Piece::Unknown, length),
        [b'.', ..] => {
            while let [b'.', next, ..] = &text[length..]
                && is_name_byte(*next)
            {
                length += 1 + count(&text[length + 1..], is_name_byte);
            }
            let rest = &text[length..];
            let dots = count(rest, |byte| byte == b'.');
            let kind = match (dots, rest.get(1..3)) {
                (0, _) => Piece::Word,
                // `t. id` is a column, "p. 12" is not.
                (1, Some([b' ', b'0'..=b'9'])) if !name_after_digits(&rest[2..]) => Piece::Proof,
                (1, _) => Piece::Open,
                _ => Piece::Proof,
            };
            (kind, length + dots)
        }
        _ => (kind, length),
    }
}

#[cfg(test)]
#[path = "prose_tests.rs"]
mod tests;
