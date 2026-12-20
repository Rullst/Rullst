### Fixed

- The Core WAF refused ordinary text for two words alone, under every
  `[app] behavior`: a sentence such as "In JavaScript: use let" (the
  `javascript:` signature matched anywhere) and Rust source such as
  `std::thread::sleep(Duration::from_millis(10));` (the `sleep(` signature).
  `javascript:` now passes inside a sentence, after a letter and one or more
  spaces when whitespace or the end of the text follows the colon, and is
  refused in every other position: at the start of a value, after a quote,
  `=`, `(`, `<`, `>` or another delimiter, after a digit, a tab or a line
  break, and whenever script follows the colon directly. `sleep(` now passes
  before a Rust `Duration` constructor (`Duration::from_secs(1)`, also behind
  `time::`, `std::time::`, `core::time::` or `tokio::time::`) and is refused
  with any other argument, such as `sleep(5)`, `sleep(delay)` and
  `time.sleep(1)`. A shell metacharacter before a command name
  (`cd app && ls src/`) and `../` (`include_str!("../static/page.css")`) are
  still refused, because that text is byte for byte what an injection looks
  like; a route that takes it lists the field in the new
  `[security] waf_body_exempt_fields`.
- The migration guide and `security-layers.md` said that the WAF rules of
  `behavior = "13.1"` refuse "a pasted URL that is already percent-encoded"
  and numeric character references. They decode the value and refuse it only
  when the decoded text matches a signature: `&#38;` and `%2520` pass,
  `&#60;script&#62;` does not. Both pages now say so, with one example that
  passes and one that is refused.
