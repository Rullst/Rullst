//! What screening a one-mebibyte body costs. Run in release:
//! `cargo test -p rullst-core --release --lib scan_cost -- --ignored --nocapture`.

use super::*;
use std::time::{Duration, Instant};

const LIMIT: usize = MAX_INSPECTED_REQUEST_BYTES;

fn padded(prefix: &str, unit: &str) -> String {
    let mut body = String::from(prefix);
    while body.len() + unit.len() <= LIMIT {
        body.push_str(unit);
    }
    body
}

fn json_strings(unit: &str) -> String {
    let mut body = String::from("[");
    while body.len() + unit.len() + 4 <= LIMIT {
        body.push('"');
        body.push_str(unit);
        body.push_str("\",");
    }
    body.push_str("\"\"]");
    body
}

fn benign_json() -> String {
    let mut body = String::from("[");
    let mut n = 0_u32;
    loop {
        let item = format!(
            r#"{{"id":{n},"name":"User {n}","email":"user{n}@example.com","active":true,"bio":"Lorem ipsum dolor sit amet, consectetur adipiscing elit; sed do eiusmod tempor (incididunt) ut labore et dolore magna aliqua.","tags":["alpha","beta"]}},"#
        );
        if body.len() + item.len() + 2 > LIMIT {
            break;
        }
        body.push_str(&item);
        n += 1;
    }
    body.pop();
    body.push(']');
    body
}

fn shapes() -> Vec<(&'static str, &'static str, String)> {
    let audit = "%25 /*x*/ &#65; \u{e9}";
    // Decodes to another text twice, and holds an executable comment and both
    // kinds of character reference.
    let every_pass = "%2541 /*x*/ /*!x*/ &#65; &tab; \u{e9}";
    vec![
        ("audit: prefix + ';'", "text/plain", padded(audit, ";")),
        ("prefix + '|'", "text/plain", padded(audit, "|")),
        ("prefix + \"'\"", "text/plain", padded(audit, "'")),
        ("prefix + \"' \"", "text/plain", padded(audit, "' ")),
        ("prefix + 'o '", "text/plain", padded(audit, "o ")),
        ("prefix + 'u '", "text/plain", padded(audit, "u ")),
        ("prefix + '<s'", "text/plain", padded(audit, "<s")),
        ("prefix + '$('", "text/plain", padded(audit, "$(")),
        ("prefix + '; '", "text/plain", padded(audit, "; ")),
        ("prefix + ';s'", "text/plain", padded(audit, ";s")),
        ("'%25' repeated", "text/plain", padded("", "%25")),
        ("'%3b' repeated", "text/plain", padded("", "%3b")),
        ("'&#59;' repeated", "text/plain", padded("&#59;", "&#59;")),
        ("'/*x*/;' repeated", "text/plain", padded("&#65;", "/*x*/;")),
        ("plain ';' (ASCII fast path)", "text/plain", padded("", ";")),
        (
            "form: a=prefix + ';'",
            "application/x-www-form-urlencoded",
            padded("a=%25+/*x*/+&#65;+\u{e9}", ";"),
        ),
        ("json: one string, prefix + ';'", "application/json", {
            let mut s = padded("{\"k\":\"%25 /*x*/ &#65; \u{e9}", ";");
            s.truncate(LIMIT - 2);
            s.push_str("\"}");
            s
        }),
        (
            "json: strings '%25;'",
            "application/json",
            json_strings("%25;"),
        ),
        (
            "json: strings '%25 /*x*/ &#65; ;'",
            "application/json",
            json_strings("%25 /*x*/ &#65; ;"),
        ),
        ("json invalid: strings '%25;' + '}'", "application/json", {
            let mut s = json_strings("%25;");
            s.pop();
            s.pop();
            s.push('}');
            s
        }),
        (
            "'a java<TAB>script: '",
            "text/plain",
            padded("", "a java\tscript: "),
        ),
        (
            "'a java&#9;script: '",
            "text/plain",
            padded("", "a java&#9;script: "),
        ),
        (
            "'a java&tab;script: '",
            "text/plain",
            padded("", "a java&tab;script: "),
        ),
        (
            "'a &#106;ava<TAB>script: '",
            "text/plain",
            padded("", "a &#106;ava\tscript: "),
        ),
        (
            "form: a='a java<TAB>script: '",
            "application/x-www-form-urlencoded",
            padded("a=", "a+java%09script%3a+"),
        ),
        (
            "json: one string 'a java<TAB>script: '",
            "application/json",
            {
                let unit = "a java\\tscript: ";
                let mut s = padded("{\"k\":\"", unit);
                while s.len() + 2 > LIMIT {
                    s.truncate(s.len() - unit.len());
                }
                s.push_str("\"}");
                s
            },
        ),
        ("'sleep/*' repeated", "text/plain", padded("", "sleep/*")),
        (
            "'sleep/**/' repeated",
            "text/plain",
            padded("", "sleep/**/"),
        ),
        ("'sleep#' repeated", "text/plain", padded("", "sleep#")),
        (
            "benchmark + '/**/'",
            "text/plain",
            padded("benchmark", "/**/"),
        ),
        (
            "'sleep<VT>' repeated",
            "text/plain",
            padded("", "sleep\u{b}"),
        ),
        (
            "'sleep<VT>(<VT>' repeated",
            "text/plain",
            padded("", "sleep\u{b}(\u{b}5 x"),
        ),
        (
            "'sleep<VT>(<VT>%25 /*x*/ &#65; ;' repeated",
            "text/plain",
            padded("", "sleep\u{b}(\u{b}%25 /*x*/ &#65; ;"),
        ),
        (
            "every pass + 'sleep/**/(%'",
            "text/plain",
            padded(every_pass, "sleep/**/(%"),
        ),
        (
            "every pass + '`sleep`(%'",
            "text/plain",
            padded(every_pass, "`sleep`(%"),
        ),
        ("every pass + ';s'", "text/plain", padded(every_pass, ";s")),
        (
            "every pass + 'union#'",
            "text/plain",
            padded(every_pass, "union#"),
        ),
        (
            "every pass + ';/**/'",
            "text/plain",
            padded(every_pass, ";/**/"),
        ),
        (
            "every pass + 'sleep/**/(' + 'or/**/' x 21 + ':'",
            "text/plain",
            padded(every_pass, &format!("sleep/**/({}:", "or/**/".repeat(21))),
        ),
        (
            "every pass + 'sleep (a+a+…+%'",
            "text/plain",
            padded(every_pass, "sleep (a+a+a+a+a+a+a+a+%"),
        ),
        // The dialects read these apart.
        (
            "every pass + '#<LF>;/**/*/'",
            "text/plain",
            padded(every_pass, "#\n;/**/*/"),
        ),
        (
            "every pass + '<LF>sl;union#;'",
            "text/plain",
            padded(every_pass, "\nsl;union#;"),
        ),
        (
            "every pass + '&&<quote>'",
            "text/plain",
            padded(every_pass, "&&'"),
        ),
        // Takes nearly the whole budget and is accepted.
        (
            "every pass + 'sleep#' x 150 + a long number + '&&<quote>'",
            "text/plain",
            {
                let (names, number) = ("sleep#".repeat(150), "1".repeat(68_000));
                padded(&format!("{every_pass}{names}\n{number}"), "&&'")
            },
        ),
        // The same shape as one string that never ends: it is read twice.
        (
            "broken JSON: <quote> + every pass + calls + '&&<quote>'",
            "application/json",
            {
                let (names, number) = ("sleep#".repeat(150), "1".repeat(33_000));
                padded(&format!("\"{every_pass}{names}\n{number}"), "&&'")
            },
        ),
        // Statements that read one tail: they spend the budget.
        (
            "every pass + ';insert u values(#' x n + 'a,' x n",
            "text/plain",
            {
                let mut s = padded(every_pass, ";insert u values(#");
                s.truncate(LIMIT / 2);
                s.push('\n');
                s.push_str(&"a,".repeat((LIMIT - s.len()) / 2));
                s
            },
        ),
        ("benign json", "application/json", benign_json()),
        (
            "benign text (lorem)",
            "text/plain",
            padded(
                "",
                "Lorem ipsum dolor sit amet, consectetur adipiscing elit. ",
            ),
        ),
    ]
}

fn median(mut runs: Vec<Duration>) -> Duration {
    runs.sort();
    runs[runs.len() / 2]
}

#[test]
#[ignore = "measurement; run in release with --ignored --nocapture"]
fn scan_cost_per_mebibyte() {
    for rules in [Ruleset::V13_1, Ruleset::V13_0] {
        for (name, content_type, body) in shapes() {
            assert!(body.len() <= LIMIT, "{name}");
            let mut headers = HeaderMap::new();
            headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
            let mut verdict = None;
            let runs = (0..9)
                .map(|_| {
                    let start = Instant::now();
                    verdict = std::hint::black_box(screen_body_bytes(
                        &headers,
                        std::hint::black_box(body.as_bytes()),
                        rules,
                        &[],
                    ));
                    start.elapsed()
                })
                .collect::<Vec<_>>();
            let mib = body.len() as f64 / LIMIT as f64;
            let ms = median(runs).as_secs_f64() * 1000.0;
            println!(
                "{rules:?}\t{name}\t{:.3} MiB\t{:.1} ms\t{:.1} ms/MiB\t{verdict:?}",
                mib,
                ms,
                ms / mib
            );
        }
    }
}
