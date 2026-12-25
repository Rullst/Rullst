//! `[security]` `waf_body_exempt_paths` and `waf_body_exempt_fields`: the
//! routes they name, their validation, and which of them a request path is.

use super::security_validation::is_exact_absolute_path;
use super::{ConfigError, SecurityConfig};

/// The longest field name `waf_body_exempt_fields` accepts, in bytes.
const MAX_FIELD_NAME_BYTES: usize = 64;

/// Whether a route segment is a `{name}` parameter.
fn is_parameter(segment: &str) -> bool {
    segment
        .strip_prefix('{')
        .and_then(|rest| rest.strip_suffix('}'))
        .is_some_and(|name| {
            !name.is_empty()
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        })
}

/// The segments of `route`, each with whether it is a `{name}` parameter.
fn segments(route: &str) -> impl Iterator<Item = (&str, bool)> {
    route
        .split('/')
        .map(|segment| (segment, is_parameter(segment)))
}

/// Whether `route` is an absolute path of literal segments and parameters:
/// with each parameter written as a literal, an exact absolute path. One
/// segment at least is literal, so no entry covers every path of a depth. A
/// route with parameters holds no empty segment before its end: the router lets
/// a parameter be empty and [`route_matches`] does not, so for `/a//b` the two
/// could name different routes.
fn is_route(route: &str) -> bool {
    let literal: Vec<&str> = segments(route)
        .map(|(segment, parameter)| if parameter { "p" } else { segment })
        .collect();
    let parameters = segments(route).any(|(_, parameter)| parameter);
    is_exact_absolute_path(&literal.join("/"))
        && !(parameters && route.contains("//"))
        && segments(route).any(|(segment, parameter)| !parameter && !segment.is_empty())
}

/// Whether the request path `path` is the route `route`: the same number of
/// segments, each literal one equal byte for byte and each parameter holding
/// one segment that is neither empty nor `.` or `..`.
///
/// The path is compared as it was sent, without percent-decoding, as the
/// router compares it. The router also gives a parameter an empty or a dot
/// segment; such a request reaches the handler with its body inspected.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn route_matches(route: &str, path: &str) -> bool {
    let mut sent = path.split('/');
    segments(route).all(|(segment, parameter)| {
        sent.next().is_some_and(|value| {
            if parameter {
                !matches!(value, "" | "." | "..")
            } else {
                value == segment
            }
        })
    }) && sent.next().is_none()
}

/// Whether some request path is both `first` and `second`, two valid routes.
fn overlap(first: &str, second: &str) -> bool {
    first.split('/').count() == second.split('/').count()
        && segments(first)
            .zip(segments(second))
            .all(|((a, a_binds), (b, b_binds))| {
                a == b || (a_binds && !b.is_empty()) || (b_binds && !a.is_empty())
            })
}

/// Whether the router prefers `first` to `second` for every request path that
/// is both: each segment is equal or a parameter of `second`, and one is
/// literal in `first` alone (`/posts/new` beside `/posts/{id}`).
fn narrower(first: &str, second: &str) -> bool {
    first.split('/').count() == second.split('/').count()
        && segments(first)
            .zip(segments(second))
            .all(|((a, a_binds), (b, b_binds))| a == b || (b_binds && (a_binds || !a.is_empty())))
        && literals(first) > literals(second)
}

/// How many segments of `route` are literal.
fn literals(route: &str) -> usize {
    segments(route).filter(|(_, parameter)| !parameter).count()
}

/// Whether `name` can be listed as an exempt field: 1 to 64 ASCII letters,
/// digits, `_` or `-`, which a form body and a JSON key spell in one way.
fn is_field_name(name: &str) -> bool {
    (1..=MAX_FIELD_NAME_BYTES).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

fn invalid(message: String) -> Result<(), ConfigError> {
    Err(ConfigError::InvalidSecurityConfiguration(message))
}

impl SecurityConfig {
    /// Whether `waf_body_exempt_paths` lists the route of the request path
    /// `path`, whose body the WAF then neither reads nor inspects.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) fn waf_exempts_body(&self, path: &str) -> bool {
        self.waf_body_exempt_paths
            .iter()
            .any(|route| route_matches(route, path))
    }

    /// The fields `waf_body_exempt_fields` lists for the route of the
    /// request path `path`; none when it lists no such route. Of `/posts/new`
    /// and `/posts/{id}` the request `/posts/new` is the first, as for a
    /// router that holds both: validation leaves only routes that one of them narrows, so the
    /// one with the most literal segments is unique.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) fn waf_exempt_fields(&self, path: &str) -> &[String] {
        self.waf_body_exempt_fields
            .iter()
            .filter(|(route, _)| route_matches(route, path))
            .max_by_key(|(route, _)| literals(route))
            .map(|(_, fields)| fields.as_slice())
            .unwrap_or_default()
    }

    /// Rejects, in `waf_body_exempt_paths` and `waf_body_exempt_fields`, a
    /// route that is not an absolute path of literal segments and `{name}`
    /// parameters or has no literal segment, a route without fields, a field
    /// name outside 1 to 64 ASCII letters, digits, `_` and `-`, a repeated
    /// entry, and two routes that one request path can be, unless both are in
    /// `waf_body_exempt_fields` and the router prefers one of them.
    pub(super) fn validate_waf_exemptions(&self) -> Result<(), ConfigError> {
        for route in &self.waf_body_exempt_paths {
            if !is_route(route) {
                return invalid(format!(
                    "WAF body exemption `{route}` must be an absolute path of literal segments and `{{name}}` parameters, with one literal segment at least"
                ));
            }
        }
        for (route, fields) in &self.waf_body_exempt_fields {
            if !is_route(route) || route.contains("//") {
                return invalid(format!(
                    "waf_body_exempt_fields route `{route}` must be an absolute path of literal segments and `{{name}}` parameters, with one literal segment at least"
                ));
            }
            if fields.is_empty() {
                return invalid(format!(
                    "waf_body_exempt_fields lists no field for `{route}`"
                ));
            }
            for (index, field) in fields.iter().enumerate() {
                if !is_field_name(field) {
                    return invalid(format!(
                        "waf_body_exempt_fields field `{field}` of `{route}` must be 1 to 64 ASCII letters, digits, `_` or `-`"
                    ));
                }
                if fields.iter().take(index).any(|earlier| earlier == field) {
                    return invalid(format!(
                        "duplicate waf_body_exempt_fields field `{field}` of `{route}`"
                    ));
                }
            }
        }
        let routes: Vec<(&String, bool)> = self
            .waf_body_exempt_paths
            .iter()
            .map(|route| (route, false))
            .chain(
                self.waf_body_exempt_fields
                    .keys()
                    .map(|route| (route, true)),
            )
            .collect();
        for (index, (route, fields)) in routes.iter().enumerate() {
            if let Some((earlier, _)) =
                routes.iter().take(index).find(|(earlier, earlier_fields)| {
                    overlap(earlier, route)
                        && !(*fields
                            && *earlier_fields
                            && (narrower(earlier, route) || narrower(route, earlier)))
                })
            {
                return invalid(if earlier == route {
                    format!("duplicate WAF body exemption `{route}`")
                } else {
                    format!(
                        "WAF body exemptions `{earlier}` and `{route}` cover the same request paths; keep one of them"
                    )
                });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "waf_exemptions_tests.rs"]
mod tests;
