use super::*;

const KEY: &[u8] = b"0123456789abcdef0123456789abcdef";

fn guard() -> FormGuard {
    FormGuard::try_new(KEY, "contact").expect("valid guard")
}

/// A moment `millis` after the fixed start of these tests.
fn at(millis: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_millis(1_800_000_000_000 + millis)
}

fn suspicious(reason: FormSuspicion) -> FormCheck {
    FormCheck::Suspicious(reason)
}

#[test]
fn the_default_limits_are_three_seconds_and_two_hours_inclusive() {
    let guard = guard();
    let token = guard.issue_at(at(0));
    let two_hours = 2 * 60 * 60 * 1_000;
    for (after, expected) in [
        (0, suspicious(FormSuspicion::TooFast)),
        (2_999, suspicious(FormSuspicion::TooFast)),
        (3_000, FormCheck::Accepted),
        (60_000, FormCheck::Accepted),
        (two_hours, FormCheck::Accepted),
        (two_hours + 1, FormCheck::Expired),
    ] {
        assert_eq!(guard.check_at(&token, "", at(after)), expected, "{after}");
    }
}

#[test]
fn configured_limits_replace_the_defaults() {
    let guard = guard()
        .try_with_times(Duration::ZERO, Duration::from_millis(10))
        .expect("valid times");
    let token = guard.issue_at(at(0));
    assert_eq!(guard.check_at(&token, "", at(0)), FormCheck::Accepted);
    assert_eq!(guard.check_at(&token, "", at(10)), FormCheck::Accepted);
    assert_eq!(guard.check_at(&token, "", at(11)), FormCheck::Expired);

    let slow = guard
        .try_with_times(Duration::from_secs(10), Duration::MAX)
        .expect("valid times");
    assert_eq!(
        slow.check_at(&token, "", at(9_999)),
        suspicious(FormSuspicion::TooFast)
    );
    assert_eq!(slow.check_at(&token, "", at(10_000)), FormCheck::Accepted);
}

#[test]
fn contradictory_times_are_an_error() {
    let second = Duration::from_secs(1);
    for (min_time, max_age) in [
        (second, second),
        (second * 2, second),
        (Duration::ZERO, Duration::ZERO),
    ] {
        let error = guard().try_with_times(min_time, max_age);
        assert!(matches!(error, Err(SecurityError::General(_))));
    }
}

#[test]
fn the_system_clock_is_used_by_issue_and_check() {
    let guard = guard();
    assert_eq!(
        guard.check(&guard.issue(), ""),
        suspicious(FormSuspicion::TooFast)
    );
    let ago = |seconds| guard.issue_at(SystemTime::now() - Duration::from_secs(seconds));
    assert_eq!(guard.check(&ago(60), ""), FormCheck::Accepted);
    assert_eq!(guard.check(&ago(3 * 60 * 60), ""), FormCheck::Expired);
}

#[test]
fn a_filled_honeypot_is_suspicious_but_the_token_is_judged_first() {
    let guard = guard();
    let token = guard.issue_at(at(0));
    let filled = suspicious(FormSuspicion::HoneypotFilled);
    for after in [0, 5_000] {
        assert_eq!(guard.check_at(&token, "x", at(after)), filled);
        assert_eq!(guard.check_at(&token, " ", at(after)), filled);
    }
    assert_eq!(
        guard.check_at(&token, "x", at(8_000_000)),
        FormCheck::Expired
    );
    assert_eq!(guard.check_at("", "x", at(5_000)), FormCheck::Invalid);
}

#[test]
fn a_time_stamp_later_than_the_clock_is_never_accepted() {
    let guard = guard();
    let token = guard.issue_at(at(100_000));
    let future = suspicious(FormSuspicion::IssuedInFuture);
    assert_eq!(guard.check_at(&token, "", at(99_999)), future);
    assert_eq!(guard.check_at(&token, "", UNIX_EPOCH), future);
    assert_eq!(
        guard.check_at(&token, "x", at(0)),
        suspicious(FormSuspicion::HoneypotFilled)
    );

    // A clock before 1970 counts as 1970.
    let before_epoch = UNIX_EPOCH - Duration::from_secs(5);
    assert_eq!(
        guard.issue_at(before_epoch),
        guard.issue_at(UNIX_EPOCH),
        "saturates"
    );
    assert_eq!(guard.check_at(&token, "", before_epoch), future);
}

#[test]
fn a_changed_time_stamp_or_tag_is_invalid() {
    let guard = guard();
    let token = guard.issue_at(at(0));
    assert_eq!(token.len(), 80);
    for index in 0..token.len() {
        let mut changed = token.clone().into_bytes();
        changed[index] = if changed[index] == b'a' { b'b' } else { b'a' };
        let changed = String::from_utf8(changed).expect("ASCII");
        assert_eq!(
            guard.check_at(&changed, "", at(5_000)),
            FormCheck::Invalid,
            "{index}"
        );
    }
    // The tag of one moment does not fit another, and the case is fixed.
    let later = guard.issue_at(at(1));
    let mixed = format!("{}{}", &later[..16], &token[16..]);
    assert_eq!(guard.check_at(&mixed, "", at(5_000)), FormCheck::Invalid);
    let upper = token.to_ascii_uppercase();
    assert_eq!(guard.check_at(&upper, "", at(5_000)), FormCheck::Invalid);
}

#[test]
fn a_token_fits_only_its_form_and_key() {
    let guard = guard();
    let other_form = FormGuard::try_new(KEY, "waitlist").expect("valid guard");
    let other_key = FormGuard::try_new([7_u8; 32], "contact").expect("valid guard");
    let same = FormGuard::try_new(KEY, "contact").expect("valid guard");
    let token = guard.issue_at(at(0));
    assert_eq!(
        other_form.check_at(&token, "", at(5_000)),
        FormCheck::Invalid
    );
    assert_eq!(
        other_key.check_at(&token, "", at(5_000)),
        FormCheck::Invalid
    );
    assert_eq!(same.check_at(&token, "", at(5_000)), FormCheck::Accepted);
}

/// The format is stable: a token issued before an update is accepted after it.
/// The expected value was computed with Python's `hmac` module.
#[test]
fn the_token_is_the_documented_hmac() {
    assert_eq!(
        guard().issue_at(at(0)),
        "aaaaabkdbifmfaaaijlhhgfamamdhhekdbnphbbacjcjhdhjhjcabcepcljophkinjomgdkdjdmhelon"
    );
}

/// Core's PII masking rewrites HTML pages. It takes 13 digits in a row for a
/// card number, which about 5 % of hexadecimal tokens have; letters cannot.
#[test]
fn filters_leave_every_token_unchanged() {
    let guard = guard();
    for step in 0..30_000 {
        let token = guard.issue_at(at(step * 977));
        assert!(token.bytes().all(|byte| (b'a'..=b'p').contains(&byte)));
        assert_eq!(rullst_core::security::mask_pii(&token), token);
        assert!(!crate::RaspInspector::inspect_text(&token), "{token}");
    }
}

#[test]
fn malformed_and_oversized_tokens_are_invalid() {
    let guard = guard();
    let token = guard.issue_at(at(0));
    let huge = "a".repeat(5_000_000);
    let multibyte = format!("{}é{}", "a".repeat(15), "a".repeat(63));
    assert_eq!(multibyte.len(), 80);
    for malformed in [
        "",
        " ",
        "a",
        &token[..79],
        &format!("{token}a"),
        &format!(" {token}"),
        &format!("{token}\n"),
        &huge,
        &multibyte,
    ] {
        assert_eq!(guard.check_at(malformed, "", at(5_000)), FormCheck::Invalid);
    }
}

#[test]
fn arbitrary_bytes_never_panic() {
    let guard = guard();
    let mut state = 0x1337_cafe_babe_u64;
    let mut next = || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (state >> 33) as usize
    };
    let alphabet = b"0a.:/w@ \xc3\xa9\xff\x00";
    for round in 0..20_000 {
        let length = if round % 2 == 0 { 80 } else { next() % 200 };
        let bytes: Vec<u8> = (0..length)
            .map(|_| match next() % 3 {
                0 => next() as u8,
                _ => alphabet[next() % alphabet.len()],
            })
            .collect();
        let text = String::from_utf8_lossy(&bytes);
        assert_eq!(guard.check(&text, &text), FormCheck::Invalid);
        let _ = contains_link(&text);
    }
}

#[test]
fn weak_keys_and_unusable_form_names_are_errors() {
    assert!(FormGuard::try_new(&KEY[..31], "contact").is_err());
    assert!(FormGuard::try_new(b"", "contact").is_err());
    assert!(FormGuard::try_new(KEY, "n".repeat(128)).is_ok());
    for name in ["", "a\0b", "line\n", &"n".repeat(129)] {
        assert!(matches!(
            FormGuard::try_new(KEY, name),
            Err(SecurityError::General(_))
        ));
    }
}

#[test]
fn debug_shows_the_settings_and_no_key_material() {
    assert_eq!(
        format!("{:?}", guard()),
        "FormGuard { form: \"contact\", min_time: 3s, max_age: 7200s, .. }"
    );
}

#[test]
fn links_are_recognised() {
    for text in [
        "https://example.com",
        "HTTP://EXAMPLE.COM",
        "Veja em https://exemplo.com.br/oferta, por favor.",
        "Olá!Acesse:http://exemplo.net",
        "(https://example.org)",
        "<a href=\"https://example.com\">oferta</a>",
        "[click](https://example.com)",
        "ftp://files.example.com/a.zip",
        "s3://bucket/key",
        "http://192.168.0.1/admin",
        "https://ação.com.br",
        "www.exemplo.com.br",
        "Visite WWW.EXEMPLO.COM hoje",
        "site:www.example.com",
        "Obrigado.www.example.com",
        "example.com/offer",
        "Our offer: bit.ly/3xYzAb.",
        "Bit.ly/3xYzAb",
        "me chama no wa.me/5511999990000",
        "siga tiktok.com/@perfil",
        "loja.exemplo.com.br/promo?x=1",
        "minha-loja.net/p",
        "(example.org/a)",
        "- item\n-www.example.com",
        "-bit.ly/3xYzAb",
        "entre no grupo t.me/+AbCdEf",
        "loja.com/?ref=1",
        "exemplo.com.br/#precos",
        "and/or example.co.uk/a",
    ] {
        assert!(contains_link(text), "{text}");
    }
}

#[test]
fn ordinary_text_is_not_a_link() {
    for text in [
        "",
        "Bom dia, gostaria de saber o preço da aula.",
        "Falei com o Sr.Silva e a Sra.Souza",
        "Nota 3.5/10 e média 7.25",
        "Este é o fim.Obrigado",
        "Gostei.Ele/ela pode responder",
        "terminou.no entanto, volto amanhã",
        "obrigado.com certeza volto",
        "See report.pdf and notes.txt",
        "arquivo.pdf/arquivo.doc",
        "Trabalho com Node.js/React",
        "main.ts/index.js/x",
        "example.com/, example.com/.",
        "open src/lib.rs/tests",
        "C:\\temp\\main.rs/x",
        "my_main.rs/x",
        "write to ana@exemplo.com",
        "ana@exemplo.com/bia@exemplo.com",
        "contato@www.exemplo.com.br",
        "ana@minha-loja.net/bia",
        "ana@loja.exemplo.net/bia",
        "I read example.com yesterday",
        "example.shop/offer",
        "Awww.que lindo",
        "www. exemplo",
        "www",
        "www..",
        "http://",
        "https:// example",
        "o prefixo :// é usado em endereços",
        "e/ou, km/h, 24/12/2026",
        "Moro em Santos.SP/RJ",
        "...me/te",
        ".me/te",
        "a..me/te",
        "às 10 a.m/p.m",
        "example.com/ ",
        "example.com/",
        "versão 1.2.3/4",
        "S.A/Ltda e n.º 5/6",
    ] {
        assert!(!contains_link(text), "{text}");
    }
}

/// The documented cost of recognising a domain by the path after it.
#[test]
fn text_shaped_like_a_domain_with_a_path_is_reported() {
    for text in ["main.rs/lib.rs", "Ex.mo/a Senhor/a"] {
        assert!(contains_link(text), "{text}");
    }
}

#[test]
fn long_text_is_read_in_linear_time() {
    for unit in ["a", ".", "/", "a.", "a/", "www", "://", "a.b/", "@a.me/"] {
        let text = unit.repeat(50_000);
        let start = std::time::Instant::now();
        assert!(!contains_link(&text), "{unit}");
        // Milliseconds when linear; a quadratic scan takes over ten seconds.
        assert!(start.elapsed() < Duration::from_secs(3), "{unit}");
    }
}
