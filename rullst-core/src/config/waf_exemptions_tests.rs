//! WAF body exemptions: which routes and fields `[security]` accepts, and
//! which request paths a route is.

#![allow(clippy::unwrap_used, clippy::field_reassign_with_default)]

use super::super::{ConfigError, RullstConfig, SecurityConfig};
use super::*;
use std::collections::BTreeMap;

fn fields(entries: &[(&str, &[&str])]) -> BTreeMap<String, Vec<String>> {
    entries
        .iter()
        .map(|(route, names)| {
            (
                (*route).to_owned(),
                names.iter().map(|name| (*name).to_owned()).collect(),
            )
        })
        .collect()
}

fn config(paths: &[&str], exempt_fields: &[(&str, &[&str])]) -> SecurityConfig {
    let mut config = SecurityConfig::default();
    config.waf_body_exempt_paths = paths.iter().map(|path| (*path).to_owned()).collect();
    config.waf_body_exempt_fields = fields(exempt_fields);
    config
}

fn error(config: &SecurityConfig) -> String {
    match config.validate() {
        Err(ConfigError::InvalidSecurityConfiguration(message)) => message,
        other => panic!("expected an invalid security configuration, got {other:?}"),
    }
}

#[test]
fn a_parameter_is_a_braced_name() {
    for parameter in ["{id}", "{post_id}", "{A1}", "{_}"] {
        assert!(is_parameter(parameter), "{parameter}");
    }
    for literal in [
        "id", "{}", "{", "}", "{id", "id}", "{a-b}", "{a b}", "{*rest}", "{a}{b}", "x{id}",
        "{id}x", "{{id}}", ":id", "*", "{\u{e9}}", "",
    ] {
        assert!(!is_parameter(literal), "{literal}");
    }
    let listed: Vec<_> = segments("/posts/{id}/edit").collect();
    assert_eq!(
        listed,
        [
            ("", false),
            ("posts", false),
            ("{id}", true),
            ("edit", false)
        ]
    );
    let first: Vec<_> = segments("/{tenant}/x{id}/").collect();
    assert_eq!(
        first,
        [
            ("", false),
            ("{tenant}", true),
            ("x{id}", false),
            ("", false)
        ]
    );
}

#[test]
fn a_route_matches_only_paths_with_its_segments() {
    for (route, path, expected) in [
        ("/profile", "/profile", true),
        ("/profile", "/profile/", false),
        ("/profile", "/Profile", false),
        ("/profile", "/profile/x", false),
        ("/profile", "/prof", false),
        ("/profile", "/profilex", false),
        ("/profile", "/x/profile", false),
        ("/profile/", "/profile/", true),
        ("/profile/", "/profile", false),
        ("/posts/{id}/edit", "/posts/7/edit", true),
        ("/posts/{id}/edit", "/posts/a-slug_1.2/edit", true),
        ("/posts/{id}/edit", "/posts/caf%C3%A9/edit", true),
        ("/posts/{id}/edit", "/posts/a%2Fb/edit", true),
        ("/posts/{id}/edit", "/posts/{id}/edit", true),
        ("/posts/{id}/edit", "/posts//edit", false),
        ("/posts/{id}/edit", "/posts/./edit", false),
        ("/posts/{id}/edit", "/posts/../edit", false),
        ("/posts/{id}/edit", "/posts/7/8/edit", false),
        ("/posts/{id}/edit", "/posts/7/edit/", false),
        ("/posts/{id}/edit", "/posts/7/edit/x", false),
        ("/posts/{id}/edit", "/posts/7/editar", false),
        ("/posts/{id}/edit", "/posts/7/EDIT", false),
        ("/posts/{id}/edit", "/posts/7/%65dit", false),
        ("/posts/{id}/edit", "/posts/7", false),
        ("/posts/{id}/edit", "/post/7/edit", false),
        ("/posts/{id}/edit", "/x/posts/7/edit", false),
        ("/posts/{id}/edit", "posts/7/edit", false),
        ("/posts/{id}/edit", "", false),
        ("/posts/{id}", "/posts/7", true),
        ("/posts/{id}", "/posts/", false),
        ("/posts/{id}", "/posts", false),
        ("/posts/{id}", "/posts/7/", false),
        ("/a/{b}/{c}", "/a/1/2", true),
        ("/a/{b}/{c}", "/a/1/", false),
        ("/a/{b}/{c}", "/a//2", false),
        ("/a/{b}/c/{d}", "/a/1/c/2", true),
        ("/a/{b}/c/{d}", "/a/1/x/2", false),
        // A literal segment stays literal.
        ("/a/b/c", "/a/b/zzz", false),
        ("/a/b/c", "/a/zzz/c", false),
        ("/{tenant}/profile", "/acme/profile", true),
        ("/{tenant}/profile", "/acme/settings", false),
        ("/{tenant}/profile", "//profile", false),
        ("/{tenant}/profile", "/acme/x/profile", false),
        ("/posts/{id", "/posts/7", false),
        ("/posts/{id", "/posts/{id", true),
    ] {
        assert_eq!(route_matches(route, path), expected, "{route} {path}");
    }
}

#[test]
fn the_exemptions_of_a_request_path_are_those_of_its_route() {
    let config = config(
        &["/lessons/answers", "/drafts/{id}"],
        &[
            ("/profile", &["bio"]),
            ("/posts/{id}/edit", &["body", "summary"]),
        ],
    );
    assert_eq!(config.validate(), Ok(()));
    for (path, body, exempt) in [
        ("/lessons/answers", true, &[][..]),
        ("/lessons/answers/", false, &[]),
        ("/drafts/7", true, &[]),
        ("/drafts/", false, &[]),
        ("/drafts/7/x", false, &[]),
        ("/profile", false, &["bio"]),
        ("/profile/7", false, &[]),
        ("/posts/7/edit", false, &["body", "summary"]),
        ("/posts/7/delete", false, &[]),
        ("/posts//edit", false, &[]),
        ("/other", false, &[]),
        ("/", false, &[]),
    ] {
        assert_eq!(config.waf_exempts_body(path), body, "{path}");
        assert_eq!(config.waf_exempt_fields(path), exempt, "{path}");
    }
    let default = SecurityConfig::default();
    assert!(default.waf_body_exempt_fields.is_empty());
    assert!(!default.waf_exempts_body("/profile"));
    assert!(default.waf_exempt_fields("/profile").is_empty());
}

#[test]
fn both_settings_are_read_from_the_security_table() {
    let inline = RullstConfig::from_toml(
        "[security]\nwaf_body_exempt_paths = [\"/drafts/{id}\"]\nwaf_body_exempt_fields = { \"/profile\" = [\"bio\"], \"/posts/{id}/edit\" = [\"body\", \"summary\"] }\n",
    )
    .unwrap()
    .security;
    let table = RullstConfig::from_toml(
        "[security]\nwaf_body_exempt_paths = [\"/drafts/{id}\"]\n\n[security.waf_body_exempt_fields]\n\"/profile\" = [\"bio\"]\n\"/posts/{id}/edit\" = [\"body\", \"summary\"]\n",
    )
    .unwrap()
    .security;
    assert_eq!(inline, table);
    assert_eq!(inline.validate(), Ok(()));
    assert_eq!(inline.waf_body_exempt_paths, ["/drafts/{id}"]);
    assert_eq!(
        inline.waf_body_exempt_fields,
        fields(&[
            ("/profile", &["bio"]),
            ("/posts/{id}/edit", &["body", "summary"])
        ])
    );
    // A value of another shape, or a route written twice, does not parse.
    for malformed in [
        "[security]\nwaf_body_exempt_fields = [\"/profile\"]\n",
        "[security]\nwaf_body_exempt_fields = { \"/profile\" = \"bio\" }\n",
        "[security]\nwaf_body_exempt_fields = { \"/profile\" = [1] }\n",
        "[security]\nwaf_body_exempt_fields = \"/profile\"\n",
        "[security.waf_body_exempt_fields]\n\"/profile\" = [\"bio\"]\n\"/profile\" = [\"name\"]\n",
    ] {
        assert!(
            matches!(
                RullstConfig::from_toml(malformed),
                Err(ConfigError::Parse(_))
            ),
            "{malformed}"
        );
    }
}

#[test]
fn a_route_is_an_absolute_path_of_literal_segments_and_parameters() {
    for route in [
        "/profile",
        "/lessons/answers/",
        "/posts/{id}",
        "/posts/{id}/edit",
        "/posts/{post_id}/comments/{id}",
        "/a/{b}/{c}",
        "/a/{a_b}",
        "/{tenant}/profile",
        "/{a}/{b}/c",
        "/{a}/b/",
    ] {
        assert!(is_route(route), "{route}");
        assert_eq!(config(&[route], &[]).validate(), Ok(()), "{route}");
        assert_eq!(config(&[], &[(route, &["bio"])]).validate(), Ok(()));
    }
    for route in [
        "/",
        "",
        "profile",
        "posts/{id}",
        // No literal segment: every path of that depth.
        "/{id}",
        "/{id}/",
        "/{a}/{b}",
        "/{a}//{b}",
        "/posts/:id",
        "/posts/{id",
        "/posts/id}",
        "/posts/{}",
        "/posts/{a-b}",
        "/posts/{id}x",
        "/posts/x{id}",
        "/posts/{a}{b}",
        "/posts/{*rest}",
        "/posts/*",
        "/posts/*rest",
        "/posts/{id}?draft=1",
        "/posts/{id}#top",
        "/posts/../{id}",
        "/posts/./{id}",
        "/posts/{id}/..",
    ] {
        assert!(!is_route(route), "{route}");
        assert_eq!(
            error(&config(&[route], &[])),
            format!(
                "WAF body exemption `{route}` must be an absolute path of literal segments and `{{name}}` parameters, with one literal segment at least"
            )
        );
        assert_eq!(
            error(&config(&[], &[(route, &["bio"])])),
            format!(
                "waf_body_exempt_fields route `{route}` must be an absolute path of literal segments and `{{name}}` parameters, with one literal segment at least"
            )
        );
    }
}

#[test]
fn a_field_name_is_plain_ascii_and_listed_once() {
    let longest = "a".repeat(64);
    for name in [
        "bio",
        "b",
        "Body_2",
        "first-name",
        "_token",
        "0",
        longest.as_str(),
    ] {
        assert!(is_field_name(name), "{name}");
        assert_eq!(config(&[], &[("/profile", &[name])]).validate(), Ok(()));
    }
    let too_long = "a".repeat(65);
    for name in [
        "",
        " ",
        "bio ",
        "my bio",
        "b%69o",
        "bio=",
        "a&b",
        "a+b",
        "a.b",
        "user[bio]",
        "bio;x",
        "<bio>",
        "b\u{ed}o",
        "bio\n",
        "*",
        too_long.as_str(),
    ] {
        assert!(!is_field_name(name), "{name:?}");
        assert_eq!(
            error(&config(&[], &[("/profile", &["name", name])])),
            format!(
                "waf_body_exempt_fields field `{name}` of `/profile` must be 1 to 64 ASCII letters, digits, `_` or `-`"
            )
        );
    }
    assert_eq!(
        error(&config(&[], &[("/profile", &[])])),
        "waf_body_exempt_fields lists no field for `/profile`"
    );
    assert_eq!(
        error(&config(&[], &[("/profile", &["bio", "name", "bio"])])),
        "duplicate waf_body_exempt_fields field `bio` of `/profile`"
    );
    // The same name under two routes, or in another case, is two fields.
    let config = config(
        &[],
        &[("/profile", &["bio", "Bio"]), ("/account", &["bio"])],
    );
    assert_eq!(config.validate(), Ok(()));
}

#[test]
fn two_routes_overlap_when_one_request_path_is_both() {
    for (first, second, expected) in [
        ("/a/b", "/a/b", true),
        ("/a/{id}", "/a/b", true),
        ("/a/b", "/a/{id}", true),
        ("/a/{id}", "/a/{slug}", true),
        ("/a/{x}/c", "/a/b/{y}", true),
        ("/a/b/{y}", "/a/{x}/c", true),
        ("/a/{x}/c", "/a/{y}/d", false),
        ("/a/b", "/a/c", false),
        ("/a/b", "/a/b/c", false),
        ("/a/b/c", "/a/b", false),
        ("/a/{id}", "/a/b/c", false),
        ("/a/{id}", "/b/{id}", false),
        // A parameter never holds an empty segment.
        ("/a/{id}", "/a/", false),
        ("/a/", "/a/{id}", false),
        ("/a/{id}/", "/a/b/", true),
        ("/{a}/x", "/y/{b}", true),
        ("/{a}/x", "/y/z", false),
    ] {
        assert_eq!(overlap(first, second), expected, "{first} {second}");
    }
}

#[test]
fn no_request_path_may_have_two_exemptions() {
    assert_eq!(
        error(&config(&["/snippets", "/snippets"], &[])),
        "duplicate WAF body exemption `/snippets`"
    );
    assert_eq!(
        error(&config(&["/posts/{id}", "/posts/{id}"], &[])),
        "duplicate WAF body exemption `/posts/{id}`"
    );
    assert_eq!(
        error(&config(&["/posts/new", "/posts/{id}"], &[])),
        "WAF body exemptions `/posts/new` and `/posts/{id}` cover the same request paths; keep one of them"
    );
    assert_eq!(
        error(&config(&["/posts/{id}"], &[("/posts/{slug}", &["body"])])),
        "WAF body exemptions `/posts/{id}` and `/posts/{slug}` cover the same request paths; keep one of them"
    );
    assert_eq!(
        error(&config(&["/profile"], &[("/profile", &["bio"])])),
        "duplicate WAF body exemption `/profile`"
    );
    // Neither route narrows the other, so nothing says which one applies.
    assert_eq!(
        error(&config(
            &[],
            &[("/posts/{id}", &["body"]), ("/posts/{slug}", &["title"])]
        )),
        "WAF body exemptions `/posts/{id}` and `/posts/{slug}` cover the same request paths; keep one of them"
    );
    assert_eq!(
        error(&config(
            &[],
            &[("/a/b/{y}", &["body"]), ("/a/{x}/c", &["body"])]
        )),
        "WAF body exemptions `/a/b/{y}` and `/a/{x}/c` cover the same request paths; keep one of them"
    );
    assert_eq!(
        error(&config(
            &[],
            &[("/a/{x}/c/d", &["body"]), ("/a/b/{y}/{z}", &["body"])]
        )),
        "WAF body exemptions `/a/b/{y}/{z}` and `/a/{x}/c/d` cover the same request paths; keep one of them"
    );
    assert_eq!(
        error(&config(
            &["/a", "/b/{x}"],
            &[("/c", &["f"]), ("/b/7", &["f"])]
        )),
        "WAF body exemptions `/b/{x}` and `/b/7` cover the same request paths; keep one of them"
    );
    // Entries that no request path shares.
    let apart = config(
        &["/posts/{id}/edit", "/posts/{id}/", "/post/new"],
        &[("/posts/{id}", &["title"]), ("/posts/", &["title"])],
    );
    assert_eq!(apart.validate(), Ok(()));
    // An invalid route is reported before an overlap with it.
    assert_eq!(
        error(&config(&["/a", "/a"], &[("/b", &["bad name"])])),
        "waf_body_exempt_fields field `bad name` of `/b` must be 1 to 64 ASCII letters, digits, `_` or `-`"
    );
}

#[test]
fn a_route_is_narrower_when_the_router_prefers_it() {
    for (first, second, expected) in [
        ("/a/b", "/a/{id}", true),
        ("/a/{id}", "/a/b", false),
        ("/a/b/{y}", "/a/{x}/{y}", true),
        ("/a/b/{z}", "/a/{x}/{y}", true),
        ("/a/{x}/c", "/a/b/{y}", false),
        ("/a/b/{y}", "/a/{x}/c", false),
        // More literal segments, and still neither covers the other.
        ("/a/{x}/c/d", "/a/b/{y}/{z}", false),
        ("/a/b/{y}/{z}", "/a/{x}/c/d", false),
        ("/a/{id}", "/a/{slug}", false),
        ("/a/b", "/a/b", false),
        ("/a/b/c", "/a/{id}", false),
        ("/a/", "/a/{id}", false),
        ("/z/b", "/a/{id}", false),
    ] {
        assert_eq!(narrower(first, second), expected, "{first} {second}");
    }
}

#[test]
fn the_literal_route_has_its_own_fields_beside_the_parameter_route() {
    let config = config(
        &[],
        &[
            ("/posts/{id}", &["body"]),
            ("/posts/new", &["prompt"]),
            ("/a/{b}/{c}", &["wide"]),
            ("/a/b/{c}", &["narrow"]),
            ("/a/b/c", &["exact"]),
        ],
    );
    assert_eq!(config.validate(), Ok(()));
    for (path, field) in [
        ("/posts/new", "prompt"),
        ("/posts/7", "body"),
        ("/a/x/y", "wide"),
        ("/a/b/y", "narrow"),
        ("/a/b/c", "exact"),
    ] {
        assert_eq!(
            config.waf_exempt_fields(path),
            [field.to_string()],
            "{path}"
        );
    }
}

/// Unlike `/posts/new` and `/posts/{id}`, the wide route sorts first here.
#[test]
fn the_narrower_route_wins_in_either_order_of_the_table() {
    let config = config(&[], &[("/a/{x}/{y}", &["wide"]), ("/a/{z}/b", &["narrow"])]);
    assert_eq!(config.validate(), Ok(()));
    assert_eq!(config.waf_exempt_fields("/a/1/b"), ["narrow".to_string()]);
    assert_eq!(config.waf_exempt_fields("/a/1/c"), ["wide".to_string()]);
}

#[test]
fn a_route_with_parameters_or_fields_has_no_empty_segment_inside() {
    for route in ["/{x}//a", "/a//{x}", "/a//b"] {
        assert!(error(&config(&[], &[(route, &["body"])])).contains("must be an absolute path"));
    }
    for route in ["/{x}//a", "/a//{x}"] {
        assert!(error(&config(&[route], &[])).contains("must be an absolute path"));
    }
    // Accepted by 13.0.0: a literal path is compared byte for byte.
    assert_eq!(config(&["/a//b", "/a/{x}/"], &[]).validate(), Ok(()));
}
