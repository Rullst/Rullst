//! Validation of the `[security]` table: browser policy, CSRF webhook
//! exemptions, CSRF static-file paths, HSTS, the trusted-proxy settings and
//! the IPv6 /48 rate-limit ceiling and the WAF's bound on body bytes in flight.
//! The WAF body exemptions are validated in
//! `waf_exemptions`.

use super::{ConfigError, SecurityConfig};

/// Accepted `rate_limit_ipv6_48_per_minute` values. The lower bound is the
/// per-client limit of `rullst_security::rate_limit_middleware`, so the /48
/// ceiling never refuses one client before its own limit does. At the upper
/// bound one /48 can hold entries of two consecutive windows, about 8,192 of
/// that middleware's 16,384 keys. `rullst-security` applies the same range.
const IPV6_48_PER_MINUTE_RANGE: std::ops::RangeInclusive<u64> = 120..=4_096;

/// Accepted `waf_max_body_bytes_in_flight` values: from one body of the
/// WAF's 1 MiB limit, so every body it accepts can be admitted alone, to
/// 1 TiB, past any memory a bound is for.
const WAF_BODY_BYTES_IN_FLIGHT_RANGE: std::ops::RangeInclusive<u64> = 1 << 20..=1 << 40;

impl SecurityConfig {
    /// Validates browser security policy, exact-path CSRF webhook
    /// exemptions, the WAF body exemptions (routes and fields), the CSRF
    /// static-file prefixes and paths, the HSTS preload requirements, the
    /// IPv6 /48 rate-limit ceiling (120 to 4,096),
    /// `waf_max_body_bytes_in_flight` (1 MiB to 1 TiB when set) and the
    /// trusted-proxy settings.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if !matches!(self.csrf_same_site.as_str(), "Lax" | "Strict" | "None") {
            return Err(ConfigError::InvalidSecurityConfiguration(format!(
                "CSRF SameSite policy `{}` must be Lax, Strict, or None",
                self.csrf_same_site
            )));
        }
        let rendered_csp = self.csp.replace("{NONCE}", "validation-nonce");
        if self.csp.trim().is_empty() || rendered_csp.parse::<http::HeaderValue>().is_err() {
            return Err(ConfigError::InvalidSecurityConfiguration(
                "CSP must be a non-empty valid HTTP header value".to_string(),
            ));
        }
        if !matches!(
            self.coep.as_str(),
            "require-corp" | "credentialless" | "unsafe-none"
        ) {
            return Err(ConfigError::InvalidSecurityConfiguration(format!(
                "COEP policy `{}` must be require-corp, credentialless, or unsafe-none",
                self.coep
            )));
        }
        if let Some(position) = self
            .user_agent_blocklist
            .iter()
            .position(|agent| agent.trim().is_empty())
        {
            return Err(ConfigError::InvalidSecurityConfiguration(format!(
                "user_agent_blocklist entry {} is empty; it would block every request",
                position + 1
            )));
        }
        let mut unique_origins = std::collections::HashSet::new();
        for origin in &self.cors_allow_origins {
            let uri = origin.parse::<http::Uri>().map_err(|_| {
                ConfigError::InvalidSecurityConfiguration(format!(
                    "CORS origin `{origin}` must be an exact HTTP(S) origin"
                ))
            })?;
            let valid_scheme = uri
                .scheme_str()
                .is_some_and(|scheme| matches!(scheme, "http" | "https"));
            let valid_origin = valid_scheme
                && uri.authority().is_some()
                && uri.path() == "/"
                && uri.query().is_none()
                && !origin.ends_with('/')
                && !origin.contains(['@', '#', '*'])
                && origin.parse::<http::HeaderValue>().is_ok();
            if !valid_origin {
                return Err(ConfigError::InvalidSecurityConfiguration(format!(
                    "CORS origin `{origin}` must be an exact HTTP(S) origin without path, query, credentials, wildcard, or trailing slash"
                )));
            }
            if !is_serialized_origin(origin, &uri) {
                return Err(ConfigError::InvalidSecurityConfiguration(format!(
                    "CORS origin `{origin}` must be written as browsers send it: lowercase scheme and host, without the default port"
                )));
            }
            if !unique_origins.insert(origin) {
                return Err(ConfigError::InvalidSecurityConfiguration(format!(
                    "duplicate CORS origin `{origin}`"
                )));
            }
        }
        validate_exact_paths(
            &self.csrf_signed_webhook_paths,
            "CSRF signed-webhook exemption",
        )?;
        self.validate_waf_exemptions()?;
        validate_static_prefixes(&self.csrf_static_prefixes)?;
        validate_exact_paths(&self.csrf_static_paths, "CSRF static path")?;
        // The browsers' preload list only accepts `includeSubDomains` with a
        // max-age of at least one year.
        if self.hsts_preload
            && !(self.hsts_include_subdomains && self.hsts_max_age_seconds >= 31_536_000)
        {
            return Err(ConfigError::InvalidSecurityConfiguration(
                "hsts_preload requires hsts_include_subdomains = true and hsts_max_age_seconds of at least 31536000 (one year)".to_string(),
            ));
        }
        if !IPV6_48_PER_MINUTE_RANGE.contains(&self.rate_limit_ipv6_48_per_minute) {
            return Err(ConfigError::InvalidSecurityConfiguration(format!(
                "rate_limit_ipv6_48_per_minute = {} must be between {} (the per-client limit of rullst_security::rate_limit_middleware) and {}",
                self.rate_limit_ipv6_48_per_minute,
                IPV6_48_PER_MINUTE_RANGE.start(),
                IPV6_48_PER_MINUTE_RANGE.end()
            )));
        }
        if let Some(bytes) = self.waf_max_body_bytes_in_flight
            && !WAF_BODY_BYTES_IN_FLIGHT_RANGE.contains(&bytes)
        {
            return Err(ConfigError::InvalidSecurityConfiguration(format!(
                "waf_max_body_bytes_in_flight = {bytes} must be between {} (1 MiB) and {} (1 TiB)",
                WAF_BODY_BYTES_IN_FLIGHT_RANGE.start(),
                WAF_BODY_BYTES_IN_FLIGHT_RANGE.end()
            )));
        }
        #[cfg(not(target_arch = "wasm32"))]
        crate::security::TrustedProxyConfig::from_security_config(self)
            .map_err(|error| ConfigError::InvalidSecurityConfiguration(error.to_string()))?;
        Ok(())
    }
}

/// Rejects a `paths` entry that is not one exact absolute path (no query,
/// fragment, wildcard, route parameter or dot segment) and duplicates;
/// `kind` names the setting in the error.
fn validate_exact_paths(paths: &[String], kind: &str) -> Result<(), ConfigError> {
    let mut unique_paths = std::collections::HashSet::new();
    for path in paths {
        if !is_exact_absolute_path(path) {
            return Err(ConfigError::InvalidSecurityConfiguration(format!(
                "{kind} `{path}` must be an exact absolute path"
            )));
        }
        if !unique_paths.insert(path) {
            return Err(ConfigError::InvalidSecurityConfiguration(format!(
                "duplicate {kind} `{path}`"
            )));
        }
    }
    Ok(())
}

/// One absolute path other than `/`, without query, fragment, wildcard,
/// route parameter or dot segment.
pub(super) fn is_exact_absolute_path(path: &str) -> bool {
    path.starts_with('/')
        && path.len() > 1
        && !path.contains(['?', '#', '*', '{', '}', ':'])
        && !path
            .split('/')
            .any(|segment| segment == ".." || segment == ".")
}

/// Rejects a CSRF static prefix that is not an exact absolute path followed
/// by `/` (so `/static/` never matches `/statics`, and `/` alone, which would
/// exempt every page, is refused) and duplicates.
fn validate_static_prefixes(prefixes: &[String]) -> Result<(), ConfigError> {
    let mut unique = std::collections::HashSet::new();
    for prefix in prefixes {
        if !prefix.strip_suffix('/').is_some_and(is_exact_absolute_path) {
            return Err(ConfigError::InvalidSecurityConfiguration(format!(
                "CSRF static prefix `{prefix}` must be an absolute path that ends with `/`, such as `/assets/`"
            )));
        }
        if !unique.insert(prefix) {
            return Err(ConfigError::InvalidSecurityConfiguration(format!(
                "duplicate CSRF static prefix `{prefix}`"
            )));
        }
    }
    Ok(())
}

/// Whether `origin` is byte-for-byte the `Origin` a browser sends for `uri`:
/// lowercase scheme and host and no default port. CORS matching compares the
/// configured value with that header exactly, so any other spelling never
/// matches.
fn is_serialized_origin(origin: &str, uri: &http::Uri) -> bool {
    let (Some(scheme), Some(host)) = (uri.scheme_str(), uri.host()) else {
        return false;
    };
    let default_port = match scheme {
        "http" => 80,
        "https" => 443,
        _ => return false,
    };
    let port = match uri.port_u16() {
        Some(port) if port == default_port => return false,
        Some(port) => format!(":{port}"),
        None => String::new(),
    };
    origin
        == format!(
            "{}://{}{port}",
            scheme.to_ascii_lowercase(),
            host.to_ascii_lowercase()
        )
}

#[cfg(test)]
#[path = "security_validation_tests.rs"]
mod tests;
