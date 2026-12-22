//! Whether what stands between the parentheses after `sleep`, `benchmark` or
//! `load_file` is prose ("sleep (7 to 9 hours)") rather than the argument of
//! a call.
//!
//! The test recognises prose and refuses everything else. It passes what no
//! database runs, because two values stand side by side (`5 minutes`,
//! `see below`), an operator has nothing to work on (`8+`), a mark of prose
//! is none of these functions' SQL (`:`, `;`, `?`, `[`) or the number of arguments is wrong; and it
//! passes bare words, which SQL reads as columns: refusing those would refuse
//! "sleep (seconds)". Of a `benchmark` it also passes two small numbers.

/// A piece of an argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Token {
    /// A word that SQL can only read as a name.
    Word,
    /// A word that joins or precedes values in an expression.
    Keyword,
    /// `interval`: its number and its unit stand side by side.
    Interval,
    /// A word that is a value without a table (`true`, `current_user`).
    Value,
    Number {
        small: bool,
    },
    Plus,
    /// `-`, `~` or `!`, which may precede a value, as `+` may.
    Sign,
    Operator,
    Comma,
    /// The end of the argument.
    Close,
    /// `:`, `;`, `?` or `[`.
    Mark,
    /// A quote, a parenthesis, a variable or anything else.
    Other,
}

/// Words that stand between, before or after values in a valid expression.
/// Two values next to each other are prose; a value next to one of these is
/// not yet.
const KEYWORDS: &[&[u8]] = &[
    b"all",
    b"and",
    b"any",
    b"as",
    b"at",
    b"between",
    b"binary",
    b"case",
    b"collate",
    b"distinct",
    b"div",
    b"else",
    b"end",
    b"escape",
    b"from",
    b"in",
    b"is",
    b"like",
    b"member",
    b"mod",
    b"not",
    b"of",
    b"or",
    b"regexp",
    b"rlike",
    b"select",
    b"some",
    b"sounds",
    b"then",
    b"using",
    b"when",
    b"xor",
];

/// Words that are values wherever they stand.
const VALUES: &[&[u8]] = &[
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

/// What the tokens of one argument have been.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Empty,
    /// Bare words only.
    Words,
    /// One number.
    Number {
        small: bool,
    },
    /// A number and `+`: "8+ hours", if a word follows.
    AtLeast,
    Expression,
}

impl Shape {
    fn with(self, token: Token) -> Self {
        match (self, token) {
            (Self::Empty | Self::Words, Token::Word | Token::Keyword | Token::Interval) => {
                Self::Words
            }
            (Self::AtLeast, Token::Word) => Self::Words,
            (Self::Empty, Token::Number { small }) => Self::Number { small },
            (Self::Number { .. }, Token::Plus) => Self::AtLeast,
            _ => Self::Expression,
        }
    }
}

/// Whether `argument`, the text after the opening parenthesis with each run
/// of separators as one space, is prose; `None` when `argument` ends before
/// that is decided and `cut` says that the text goes on. `benchmark` takes two
/// arguments, the other functions one.
pub(super) fn is_prose(argument: &[u8], cut: bool, benchmark: bool) -> Option<bool> {
    let mut rest = argument;
    let mut count = None;
    let mut shape = Shape::Empty;
    let mut before = None;
    let mut interval = false;
    loop {
        rest = rest.strip_prefix(b" ").unwrap_or(rest);
        let (token, length) = token(rest);
        rest = rest.get(length..).unwrap_or_default();
        if rest.is_empty() && cut {
            return None;
        }
        let nothing_to_work_on = matches!(
            before,
            None | Some(Token::Plus | Token::Sign | Token::Operator)
        );
        match token {
            Token::Other => return Some(false),
            Token::Mark => return Some(true),
            Token::Operator if nothing_to_work_on => return Some(true),
            Token::Comma => {
                // A missing value, a second argument of a function that
                // takes one, or a third.
                if nothing_to_work_on || !benchmark || count.is_some() {
                    return Some(true);
                }
                count = Some(shape);
                (shape, before) = (Shape::Empty, None);
                continue;
            }
            Token::Close => {
                let prose = match (benchmark, count) {
                    (false, _) => shape == Shape::Words,
                    (true, None) => true,
                    (true, Some(count)) => is_idle(count, shape),
                };
                return Some(prose || nothing_to_work_on);
            }
            Token::Word | Token::Value | Token::Number { .. } => {
                if matches!(
                    before,
                    Some(Token::Word | Token::Value | Token::Number { .. })
                ) {
                    if !interval {
                        return Some(true);
                    }
                    interval = false;
                }
            }
            Token::Interval => interval = true,
            Token::Keyword | Token::Plus | Token::Sign | Token::Operator => {}
        }
        shape = shape.with(token);
        before = Some(token);
    }
}

/// Whether two arguments of `benchmark` take no measurable time: "(3, 4)",
/// "(100,000)", "(2023, sorted)", "(fast, slow)".
fn is_idle(count: Shape, expression: Shape) -> bool {
    matches!(count, Shape::Number { small: true } | Shape::Words)
        && matches!(expression, Shape::Number { .. } | Shape::Words)
}

/// The token at the start of `text`, and its length.
fn token(text: &[u8]) -> (Token, usize) {
    let Some(&first) = text.first() else {
        return (Token::Close, 0);
    };
    let run = |include: fn(u8) -> bool| text.iter().take_while(|byte| include(**byte)).count();
    match first {
        b')' => (Token::Close, 1),
        b',' => (Token::Comma, 1),
        b':' | b';' | b'?' | b'[' => (Token::Mark, 1),
        b'+' => (Token::Plus, 1),
        b'-' | b'~' | b'!' => (Token::Sign, 1),
        b'*' | b'/' | b'%' | b'<' | b'>' | b'=' | b'|' | b'&' | b'^' => {
            (Token::Operator, run(|byte| b"*/%<>=|&^".contains(&byte)))
        }
        b'.' if !text.get(1).is_some_and(u8::is_ascii_digit) => (Token::Operator, 1),
        _ if first == b'.' || is_name_byte(first) => named(text),
        _ => (Token::Other, 1),
    }
}

/// A number or a word. A word may hold `.`, `-`, `/` ("self-reported",
/// "src/main.rs") and an apostrophe before a letter ("don't").
fn named(text: &[u8]) -> (Token, usize) {
    let length = text
        .iter()
        .take_while(|byte| is_name_byte(**byte) || **byte == b'.')
        .count();
    let (name, rest) = text.split_at(length);
    if is_number(name) {
        let small = name.len() < 6 && !name.iter().any(u8::is_ascii_alphabetic);
        return (Token::Number { small }, length);
    }
    let kind = if name == b"interval" {
        Token::Interval
    } else if VALUES.contains(&name) {
        Token::Value
    } else if KEYWORDS.contains(&name) || name.first() == Some(&b'_') {
        // `_utf8` and the like precede a string or a number.
        Token::Keyword
    } else {
        Token::Word
    };
    match rest {
        [b'\'', letter, ..]
            if kind == Token::Word && name.len() > 1 && letter.is_ascii_alphabetic() =>
        {
            let tail = &rest[1..];
            let more = tail.iter().take_while(|byte| is_name_byte(**byte)).count();
            (kind, length + 1 + more)
        }
        // `x'2f'`, `n"a"`: a literal.
        [b'\'' | b'"', ..] => (Token::Other, length),
        [b'-' | b'/', next, ..] if kind == Token::Word && is_name_byte(*next) => {
            let (_, more) = named(&rest[1..]);
            (kind, length + 1 + more)
        }
        _ => (kind, length),
    }
}

fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || !byte.is_ascii()
}

/// `5`, `0.5`, `.5`, `1e6`, `0xff`, `0b11`; `5s` and `1e` are names.
fn is_number(name: &[u8]) -> bool {
    let all =
        |digits: &[u8], digit: fn(&u8) -> bool| !digits.is_empty() && digits.iter().all(digit);
    if let Some(digits) = name.strip_prefix(b"0x") {
        return all(digits, u8::is_ascii_hexdigit);
    }
    if let Some(digits) = name.strip_prefix(b"0b") {
        return all(digits, |byte| matches!(byte, b'0' | b'1'));
    }
    let mut parts = name.splitn(2, |byte| *byte == b'e');
    let mantissa = parts.next().unwrap_or_default();
    let exponent = parts.next();
    mantissa.iter().any(u8::is_ascii_digit)
        && all(mantissa, |byte| byte.is_ascii_digit() || *byte == b'.')
        && exponent.is_none_or(|digits| all(digits, u8::is_ascii_digit))
}

#[cfg(test)]
#[path = "prose_tests.rs"]
mod tests;
