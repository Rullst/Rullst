//! Multiline `if` condition tracking and helper-function summaries for
//! [`super::csrf_scripts`].

use super::super::script_tokens::{
    Token, arguments, group_end, operand_end, operand_start, punct, receiver_start, word,
};
use super::{EQUAL_CALLS, EQUAL_MATCHERS};
use std::collections::BTreeMap;

/// Tracks an `if` / `elif` condition that spans several lines.
#[derive(Debug, Default, Clone, Copy)]
pub(in super::super) struct IfState {
    paren_depth: usize,
    py_continuation: bool,
}

impl IfState {
    /// Returns the `[start, end)` token slice of the `if`/`elif` condition on
    /// this line, updating state when the condition continues onto the next.
    pub(in super::super) fn condition_range(
        &mut self,
        tokens: &[Token],
        raw_line: &str,
        python: bool,
    ) -> Option<(usize, usize)> {
        if self.paren_depth > 0 {
            return Some(self.continue_parens(tokens));
        }
        if self.py_continuation {
            return Some(self.continue_python(tokens, raw_line));
        }
        let start = tokens
            .iter()
            .position(|token| !(matches!(token, Token::Close) || word(Some(token), "else")))?;
        if !(word(tokens.get(start), "if") || word(tokens.get(start), "elif")) {
            return None;
        }
        if matches!(tokens.get(start + 1), Some(Token::Open)) {
            self.paren_depth = 1;
            let (_, end) = advance_parens(tokens, start + 2, &mut self.paren_depth);
            return Some((start + 2, end));
        }
        if let Some(colon) = colon_index(tokens, start + 1) {
            return Some((start + 1, colon));
        }
        if python && has_line_continuation(raw_line) {
            self.py_continuation = true;
        }
        Some((start + 1, tokens.len()))
    }

    fn continue_parens(&mut self, tokens: &[Token]) -> (usize, usize) {
        let (_, end) = advance_parens(tokens, 0, &mut self.paren_depth);
        (0, end)
    }

    fn continue_python(&mut self, tokens: &[Token], raw_line: &str) -> (usize, usize) {
        if let Some(colon) = colon_index(tokens, 0) {
            self.py_continuation = false;
            return (0, colon);
        }
        self.py_continuation = has_line_continuation(raw_line);
        (0, tokens.len())
    }
}

fn advance_parens(tokens: &[Token], start: usize, depth: &mut usize) -> (bool, usize) {
    for (index, token) in tokens.iter().enumerate().skip(start) {
        match token {
            Token::Open => *depth += 1,
            Token::Close => {
                *depth = depth.saturating_sub(1);
                if *depth == 0 {
                    return (true, index);
                }
            }
            _ => {}
        }
    }
    (false, tokens.len())
}

fn colon_index(tokens: &[Token], start: usize) -> Option<usize> {
    (start..tokens.len()).find(|index| punct(tokens.get(*index), ":"))
}

fn has_line_continuation(raw_line: &str) -> bool {
    raw_line
        .split('#')
        .next()
        .unwrap_or(raw_line)
        .trim_end()
        .ends_with('\\')
}

/// How a script helper function compares two of its positional arguments.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(in super::super) struct HelperSummary {
    /// Pairs `(a, b)` where the helper asserts/enforces `a == b`.
    pub assert_eq: Vec<(usize, usize)>,
    /// Pairs `(a, b)` where the helper returns whether `a == b`.
    pub pred_eq: Vec<(usize, usize)>,
    /// Pairs `(needle, haystack)` where the helper asserts containment.
    pub assert_contains: Vec<(usize, usize)>,
    /// Pairs `(needle, haystack)` where the helper returns containment.
    pub pred_contains: Vec<(usize, usize)>,
}

impl HelperSummary {
    fn is_empty(&self) -> bool {
        self.assert_eq.is_empty()
            && self.pred_eq.is_empty()
            && self.assert_contains.is_empty()
            && self.pred_contains.is_empty()
    }
}

/// Header of a helper declaration in JS/TS or Python.
struct FunctionHeader {
    name: String,
    params: BTreeMap<String, usize>,
    single_expr_start: Option<usize>,
    starts_block: bool,
    indent: usize,
}

/// Scans `lines` (`(raw_line, tokens)`) for local helper functions that check
/// equality or containment between parameters.
pub(in super::super) fn collect_helpers(
    lines: &[(&str, Vec<Token>)],
    python: bool,
) -> BTreeMap<String, HelperSummary> {
    let mut helpers = BTreeMap::new();
    let mut line_index = 0usize;
    while line_index < lines.len() {
        let (raw, tokens) = &lines[line_index];
        let Some(header) = parse_header(tokens, raw, python) else {
            line_index += 1;
            continue;
        };
        let mut summary = HelperSummary::default();
        let next_line = scan_helper_body(lines, line_index, &header, python, &mut summary);
        if !summary.is_empty() {
            helpers.insert(header.name, summary);
        }
        line_index = next_line;
    }
    helpers
}

fn scan_helper_body(
    lines: &[(&str, Vec<Token>)],
    header_line: usize,
    header: &FunctionHeader,
    python: bool,
    summary: &mut HelperSummary,
) -> usize {
    if let Some(expr_start) = header.single_expr_start {
        let (raw, tokens) = &lines[header_line];
        inspect_body_tokens(
            &tokens[expr_start..],
            &header.params,
            None,
            python,
            true,
            summary,
        );
        let _ = raw;
        return header_line + 1;
    }
    let mut if_state = IfState::default();
    let mut brace_depth = usize::from(header.starts_block);
    let mut index = header_line + 1;
    while index < lines.len() {
        let (raw, tokens) = &lines[index];
        if python {
            if !tokens.is_empty() && leading_indent(raw) <= header.indent {
                break;
            }
        } else {
            update_brace_depth(tokens, &mut brace_depth);
        }
        let cond = if_state.condition_range(tokens, raw, python);
        let is_return = word(tokens.first(), "return");
        inspect_body_tokens(tokens, &header.params, cond, python, is_return, summary);
        index += 1;
        if !python && brace_depth == 0 {
            break;
        }
    }
    index
}

fn update_brace_depth(tokens: &[Token], depth: &mut usize) {
    for token in tokens {
        match token {
            Token::Open => *depth += 1,
            Token::Close => *depth = depth.saturating_sub(1),
            _ => {}
        }
    }
}

fn leading_indent(line: &str) -> usize {
    line.bytes()
        .take_while(|byte| *byte == b' ' || *byte == b'\t')
        .count()
}

fn parse_header(tokens: &[Token], raw_line: &str, python: bool) -> Option<FunctionHeader> {
    if python {
        return parse_python_def(tokens, raw_line);
    }
    parse_js_function(tokens, raw_line).or_else(|| parse_js_arrow(tokens, raw_line))
}

fn parse_python_def(tokens: &[Token], raw_line: &str) -> Option<FunctionHeader> {
    let mut cursor = usize::from(word(tokens.first(), "async"));
    if !word(tokens.get(cursor), "def") {
        return None;
    }
    cursor += 1;
    let Token::Word(name) = tokens.get(cursor)? else {
        return None;
    };
    let open = cursor + 1;
    if !matches!(tokens.get(open), Some(Token::Open)) {
        return None;
    }
    let params = extract_params(tokens, open, true);
    (!params.is_empty()).then(|| FunctionHeader {
        name: name.clone(),
        params,
        single_expr_start: None,
        starts_block: false,
        indent: leading_indent(raw_line),
    })
}

fn parse_js_function(tokens: &[Token], raw_line: &str) -> Option<FunctionHeader> {
    let mut cursor = 0usize;
    while matches!(tokens.get(cursor), Some(Token::Word(w)) if matches!(w.as_str(), "export" | "default" | "async"))
    {
        cursor += 1;
    }
    if !word(tokens.get(cursor), "function") {
        return None;
    }
    let Token::Word(name) = tokens.get(cursor + 1)? else {
        return None;
    };
    let open = cursor + 2;
    if !matches!(tokens.get(open), Some(Token::Open)) {
        return None;
    }
    let params = extract_params(tokens, open, false);
    (!params.is_empty()).then(|| FunctionHeader {
        name: name.clone(),
        params,
        single_expr_start: None,
        starts_block: raw_line.contains('{'),
        indent: 0,
    })
}

fn parse_js_arrow(tokens: &[Token], raw_line: &str) -> Option<FunctionHeader> {
    let cursor = usize::from(word(tokens.first(), "export"));
    if !matches!(tokens.get(cursor), Some(Token::Word(w)) if matches!(w.as_str(), "const" | "let" | "var"))
    {
        return None;
    }
    let Token::Word(name) = tokens.get(cursor + 1)? else {
        return None;
    };
    let eq = (cursor + 2..tokens.len()).find(|i| punct(tokens.get(*i), "="))?;
    let mut open = eq + 1;
    if word(tokens.get(open), "async") {
        open += 1;
    }
    if !matches!(tokens.get(open), Some(Token::Open)) {
        return None;
    }
    let close = group_end(tokens, open);
    let arrow = (close + 1..tokens.len()).find(|i| punct(tokens.get(*i), "=>"))?;
    let params = extract_params(tokens, open, false);
    if params.is_empty() {
        return None;
    }
    let after_arrow = raw_line
        .split_once("=>")
        .map_or("", |(_, right)| right.trim_start());
    let single_expr_start = (!after_arrow.starts_with('{')).then_some(arrow + 1);
    Some(FunctionHeader {
        name: name.clone(),
        params,
        single_expr_start,
        starts_block: after_arrow.starts_with('{'),
        indent: 0,
    })
}

fn extract_params(tokens: &[Token], open: usize, strip_self: bool) -> BTreeMap<String, usize> {
    let mut names = Vec::new();
    for arg in arguments(tokens, open) {
        let Some(Token::Word(param)) = arg.first() else {
            continue;
        };
        if param == "/" || param == "*" {
            continue;
        }
        names.push(param.clone());
    }
    let skip = usize::from(
        strip_self && matches!(names.first().map(String::as_str), Some("self" | "cls")),
    );
    names
        .into_iter()
        .skip(skip)
        .enumerate()
        .map(|(index, name)| (name, index))
        .collect()
}

/// If `slice` references exactly one helper parameter outside property names,
/// returns its 0-based index.
fn single_param(tokens: &[Token], params: &BTreeMap<String, usize>) -> Option<usize> {
    let mut found = None;
    for (index, token) in tokens.iter().enumerate() {
        let Token::Word(name) = token else {
            continue;
        };
        let is_property = index.checked_sub(1).is_some_and(|before| {
            punct(tokens.get(before), ".") || punct(tokens.get(before), "?.")
        });
        if is_property {
            continue;
        }
        if let Some(&param_index) = params.get(name) {
            if found.is_some_and(|prev| prev != param_index) {
                return None;
            }
            found = Some(param_index);
        }
    }
    found
}

fn inspect_body_tokens(
    tokens: &[Token],
    params: &BTreeMap<String, usize>,
    condition: Option<(usize, usize)>,
    python: bool,
    is_return: bool,
    summary: &mut HelperSummary,
) {
    let guarded =
        |index: usize| condition.is_some_and(|(start, end)| (start..end).contains(&index));
    for index in 0..tokens.len() {
        let opens_call = matches!(tokens.get(index + 1), Some(Token::Open));
        match &tokens[index] {
            Token::Punct(op) if matches!(op.as_str(), "===" | "==" | "!==" | "!=") => {
                let left = &tokens[operand_start(tokens, index)..index];
                let right = &tokens[index + 1..operand_end(tokens, index + 1)];
                if let (Some(a), Some(b)) =
                    (single_param(left, params), single_param(right, params))
                    && a != b
                {
                    record_equality(
                        op.starts_with('='),
                        guarded(index),
                        is_return,
                        (a, b),
                        summary,
                    );
                }
            }
            Token::Word(name) if opens_call && EQUAL_CALLS.contains(&name.as_str()) => {
                if let [first, second, ..] = arguments(tokens, index + 1).as_slice()
                    && let (Some(a), Some(b)) =
                        (single_param(first, params), single_param(second, params))
                    && a != b
                {
                    summary.assert_eq.push((a, b));
                }
            }
            Token::Word(name) if opens_call && name == "assertIn" => {
                if let [needle, haystack, ..] = arguments(tokens, index + 1).as_slice()
                    && let (Some(n), Some(h)) =
                        (single_param(needle, params), single_param(haystack, params))
                    && n != h
                {
                    summary.assert_contains.push((n, h));
                }
            }
            Token::Word(name) if opens_call && name == "expect" => {
                inspect_expect(tokens, index + 1, params, summary);
            }
            Token::Word(name)
                if opens_call
                    && name == "includes"
                    && punct(index.checked_sub(1).and_then(|at| tokens.get(at)), ".") =>
            {
                let start = receiver_start(tokens, index - 1);
                let negated = punct(start.checked_sub(1).and_then(|at| tokens.get(at)), "!");
                let needle = &tokens[index + 2..group_end(tokens, index + 1)];
                let haystack = &tokens[start..index - 1];
                if let (Some(n), Some(h)) =
                    (single_param(needle, params), single_param(haystack, params))
                    && n != h
                {
                    record_containment(negated, guarded(index), is_return, (n, h), summary);
                }
            }
            Token::Word(name) if python && name == "in" => {
                let negated = word(index.checked_sub(1).and_then(|at| tokens.get(at)), "not");
                let end = if negated { index - 1 } else { index };
                let start = operand_start(tokens, end);
                if word(start.checked_sub(1).and_then(|at| tokens.get(at)), "for") {
                    continue;
                }
                let haystack = &tokens[index + 1..operand_end(tokens, index + 1)];
                if let (Some(n), Some(h)) = (
                    single_param(&tokens[start..end], params),
                    single_param(haystack, params),
                ) && n != h
                {
                    record_containment(negated, guarded(index), is_return, (n, h), summary);
                }
            }
            _ => {}
        }
    }
}

fn record_equality(
    equal: bool,
    guarded: bool,
    is_return: bool,
    pair: (usize, usize),
    summary: &mut HelperSummary,
) {
    if is_return && equal && !guarded {
        summary.pred_eq.push(pair);
    } else if !is_return && equal != guarded {
        summary.assert_eq.push(pair);
    }
}

fn record_containment(
    negated: bool,
    guarded: bool,
    is_return: bool,
    pair: (usize, usize),
    summary: &mut HelperSummary,
) {
    if is_return && !negated && !guarded {
        summary.pred_contains.push(pair);
    } else if !is_return && negated == guarded {
        summary.assert_contains.push(pair);
    }
}

fn inspect_expect(
    tokens: &[Token],
    open: usize,
    params: &BTreeMap<String, usize>,
    summary: &mut HelperSummary,
) {
    let close = group_end(tokens, open);
    let Some(subject) = single_param(&tokens[(open + 1).min(close)..close], params) else {
        return;
    };
    let mut negated = false;
    let mut index = close + 1;
    while punct(tokens.get(index), ".") {
        let Some(Token::Word(link)) = tokens.get(index + 1) else {
            return;
        };
        if !matches!(tokens.get(index + 2), Some(Token::Open)) {
            negated |= link == "not";
            index += 2;
            continue;
        }
        let expected_tokens = &tokens[index + 3..group_end(tokens, index + 2)];
        if !negated
            && let Some(expected) = single_param(expected_tokens, params)
            && expected != subject
        {
            if link == "toContain" {
                summary.assert_contains.push((expected, subject));
            } else if EQUAL_MATCHERS.contains(&link.as_str()) {
                summary.assert_eq.push((subject, expected));
            }
        }
        return;
    }
}
