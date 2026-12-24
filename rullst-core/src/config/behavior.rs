//! `[app] behavior`: opt-in compatibility version for framework defaults.

use serde::Deserialize;
use std::fmt;

/// Framework default behavior version selected under `[app] behavior` in
/// `Rullst.toml`.
///
/// Omitting `[app] behavior` selects [`BehaviorVersion::V13_0`], so existing
/// 13.0 applications keep their defaults on minor upgrades. New projects set
/// `"13.1"`, which:
/// - requires release builds to specify `RULLST_ENV` (or `APP_ENV` /
///   `[app].env`) explicitly instead of defaulting to development;
/// - shares [`SecurityConfig`](crate::config::SecurityConfig) through
///   `Extension<Arc<SecurityConfig>>` in [`Server`](crate::Server)'s security
///   baseline instead of cloning an owned `SecurityConfig` on every request.
///   The baseline then installs no owned value: a handler that extracts
///   `Extension<SecurityConfig>` must extract `Extension<Arc<SecurityConfig>>`
///   instead, or its route answers `500` (a missing request extension);
/// - adds the WAF rules introduced in 13.1.0 to the ones 13.0.0 applied: an
///   inline `<svg` tag, the event-handler attributes `onload`, `onerror`,
///   `onfocus` and `onmouseover` followed by optional spaces and `=`, numeric
///   HTML character references, a second percent-decoding pass, the
///   content of MySQL executable comments (`/*!50000 … */`) and, since
///   13.1.0-rc.2, more forms of SQL calls and chained statements. They
///   refuse requests that 13.0.0 accepted, such as a form field holding an
///   inline SVG icon or the text `window.onload = init`;
/// - runs [`Server::rate_limit`](crate::Server::rate_limit)'s limiter inside
///   the security baseline, after the secure headers and CORS and before the
///   WAF and CSRF, so a request it refuses has nothing of its head or body
///   screened or read; every request it admits then takes a token, also one
///   that the WAF, CSRF or lifecycle admission refuses;
/// - runs [`Server::shield`](crate::Server::shield)'s Traffic Shield in the
///   same place, just before the limiter: a request it sheds gets `503`
///   before its head is screened or its body read and takes no limiter
///   token, an admitted request stays counted until the handler is done with
///   it, and lifecycle admission comes after the shield;
/// - withholds the `rullst_csrf` cookie that a first `GET` or `HEAD` mints
///   from every response that a shared cache may store (RFC 9111): one whose
///   `Cache-Control` has neither `no-store` nor `private`, such as
///   `max-age=300` or `no-cache` alone, instead of only from one marked
///   `public` or `s-maxage`. A response without `Cache-Control`, which the
///   secure headers label `no-store`, still gets the cookie;
/// - turns on the ORM's strict transactions
///   (`Orm::set_strict_transactions`) for the pool that `Server` or Artisan
///   opens: on PostgreSQL an `Orm::transaction` closure that ignores a failed
///   statement and returns `Ok` gets an error, because PostgreSQL stored
///   nothing, and `Orm::raw` refuses `COMMIT`, `ROLLBACK` and the like inside
///   the closure.
///
/// Outside [`Server`](crate::Server),
/// [`waf_middleware`](crate::security::waf_middleware) and
/// [`apply_security_baseline`](crate::security::apply_security_baseline) read
/// the version from a `BehaviorVersion` request extension
/// (`.layer(Extension(BehaviorVersion::V13_1))`), else from
/// [`RullstConfig::global`](crate::config::RullstConfig::global).
///
/// Added in 13.1.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Deserialize)]
#[non_exhaustive]
pub enum BehaviorVersion {
    /// Defaults shipped in Rullst `13.0.0`.
    #[default]
    #[serde(rename = "13.0")]
    V13_0,
    /// Opt-in defaults introduced in Rullst `13.1.0`: release builds refuse to
    /// start unless `RULLST_ENV`, `APP_ENV`, or `[app].env` is set,
    /// `Server`'s security baseline installs `Extension<Arc<SecurityConfig>>`
    /// without cloning `SecurityConfig` per request (and no owned
    /// `Extension<SecurityConfig>`), the WAF adds the rules introduced in
    /// 13.1.0, `Server::shield` then `Server::rate_limit` decide before
    /// the WAF and CSRF, the CSRF cookie is withheld from every response
    /// that a shared cache may store, and the ORM's transactions are strict.
    #[serde(rename = "13.1")]
    V13_1,
}

impl BehaviorVersion {
    /// Returns the newest behavior version offered by this Rullst release.
    pub const fn latest() -> Self {
        Self::V13_1
    }

    /// Returns the `Rullst.toml` string identifier for this behavior version.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::V13_0 => "13.0",
            Self::V13_1 => "13.1",
        }
    }

    /// Whether release builds refuse to start without an explicit environment.
    pub const fn requires_explicit_env_in_release(self) -> bool {
        matches!(self, Self::V13_1)
    }

    /// Whether [`Server`](crate::Server)'s security baseline shares
    /// [`SecurityConfig`](crate::config::SecurityConfig) via
    /// `Extension<Arc<SecurityConfig>>` instead of cloning an owned
    /// `SecurityConfig` into every request's extensions.
    pub const fn shares_security_config_extension(self) -> bool {
        matches!(self, Self::V13_1)
    }

    /// Whether [`Server::shield`](crate::Server::shield)'s Traffic Shield and
    /// [`Server::rate_limit`](crate::Server::rate_limit)'s limiter decide
    /// inside the security baseline, before the WAF screens the request and
    /// CSRF reads its body, instead of after the baseline and lifecycle
    /// admission.
    /// Only `Server`, which WebAssembly builds do not have, reads it.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) const fn admits_before_request_checks(self) -> bool {
        matches!(self, Self::V13_1)
    }

    /// Whether the CSRF middleware withholds a minted `rullst_csrf` cookie
    /// from every response that a shared cache may store (a `Cache-Control`
    /// without `no-store` or `private`), instead of only from one marked
    /// `public` or `s-maxage`.
    /// WebAssembly builds have no CSRF middleware.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) const fn withholds_csrf_cookie_from_storable_responses(self) -> bool {
        matches!(self, Self::V13_1)
    }

    /// Whether the pool that `Server` or Artisan opens gets
    /// `OrmConfig::with_strict_transactions`.
    #[cfg(feature = "orm")]
    pub(crate) const fn has_strict_transactions(self) -> bool {
        matches!(self, Self::V13_1)
    }
}

impl fmt::Display for BehaviorVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn behavior_versions_order_and_require_explicit_env_in_13_1() {
        assert_eq!(BehaviorVersion::default(), BehaviorVersion::V13_0);
        assert_eq!(BehaviorVersion::latest(), BehaviorVersion::V13_1);
        assert!(BehaviorVersion::V13_0 < BehaviorVersion::V13_1);

        assert_eq!(BehaviorVersion::V13_0.as_str(), "13.0");
        assert_eq!(BehaviorVersion::V13_0.to_string(), "13.0");
        assert!(!BehaviorVersion::V13_0.requires_explicit_env_in_release());
        assert!(!BehaviorVersion::V13_0.shares_security_config_extension());
        assert!(!BehaviorVersion::V13_0.admits_before_request_checks());
        assert!(!BehaviorVersion::V13_0.withholds_csrf_cookie_from_storable_responses());

        assert_eq!(BehaviorVersion::V13_1.as_str(), "13.1");
        assert_eq!(BehaviorVersion::V13_1.to_string(), "13.1");
        assert!(BehaviorVersion::V13_1.requires_explicit_env_in_release());
        assert!(BehaviorVersion::V13_1.shares_security_config_extension());
        assert!(BehaviorVersion::V13_1.admits_before_request_checks());
        assert!(BehaviorVersion::V13_1.withholds_csrf_cookie_from_storable_responses());
    }

    #[test]
    fn rullst_toml_selects_behavior_version_by_name() {
        let parse = |toml: &str| crate::config::RullstConfig::from_toml(toml);
        assert_eq!(parse("").unwrap().app.behavior, BehaviorVersion::V13_0);
        for (name, version) in [
            ("13.0", BehaviorVersion::V13_0),
            ("13.1", BehaviorVersion::V13_1),
        ] {
            let config = parse(&format!("[app]\nbehavior = \"{name}\"\n")).unwrap();
            assert_eq!(config.app.behavior, version, "{name}");
        }
        assert!(matches!(
            parse("[app]\nbehavior = \"13.99\"\n"),
            Err(crate::config::ConfigError::Parse(_))
        ));
    }
}
