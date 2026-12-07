//! Process-environment, `.env` and listen-address resolution helpers for the
//! server builder.

use super::ServerError;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;

/// The socket address for a `HOST` value: `host:port` as before, a bare IPv6
/// address such as `::`, or `localhost` (`127.0.0.1`). Host names are never
/// resolved.
pub(super) fn listen_address(host: &str, port: u16) -> Option<SocketAddr> {
    if let Ok(address) = format!("{host}:{port}").parse() {
        return Some(address);
    }
    if host.eq_ignore_ascii_case("localhost") {
        return Some(SocketAddr::from(([127, 0, 0, 1], port)));
    }
    host.parse::<std::net::IpAddr>()
        .ok()
        .map(|ip| SocketAddr::new(ip, port))
}

/// Reads an optional process environment variable for database URL resolution.
///
/// An absent variable is `None`; a non-Unicode value is a configuration error
/// that names the variable but never contains its value. Hidden support API for
/// first-party tools such as Rullst Studio, not a stable extension point.
// Used by `rullst-studio`.
#[doc(hidden)]
pub fn read_optional_environment_variable(name: &str) -> Result<Option<String>, ServerError> {
    match std::env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(std::env::VarError::NotUnicode(_)) => Err(ServerError::Configuration(format!(
            "{name} is not valid Unicode"
        ))),
    }
}

/// Parses an on/off setting: `true`/`false`, `1`/`0`, `yes`/`no` or
/// `on`/`off`, in any case; anything else is a configuration error that names
/// `variable`.
pub(in crate::server) fn parse_switch(variable: &str, value: &str) -> Result<bool, ServerError> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        _ => Err(ServerError::Configuration(format!(
            "{variable} must be true or false"
        ))),
    }
}

/// The panic console, `/_rullst/explain`, the retired `/_rullst/autofix` and
/// `/_rullst/errors/{id}` are mounted only in debug builds running in
/// Development, like hot reload and the generation probe. An unset environment
/// resolves to Development, so a release binary must not rely on the
/// environment alone.
pub(in crate::server) fn development_console_enabled(
    debug_build: bool,
    environment: crate::config::Environment,
) -> bool {
    debug_build && environment.allows_development_tools()
}

/// The warning for a server that listens on `ip` without the staging and
/// production defaults, or `None` on a loopback address and in staging and
/// production. With no `RULLST_ENV`, `APP_ENV` or `[app].env` the environment
/// is Development, so a release binary started with `HOST=0.0.0.0` and no
/// environment setting serves the network with development defaults.
pub(in crate::server) fn insecure_listen_warning(
    environment: crate::config::Environment,
    ip: std::net::IpAddr,
) -> Option<&'static str> {
    if environment.requires_secure_defaults() || ip.to_canonical().is_loopback() {
        return None;
    }
    Some(if environment.allows_development_tools() {
        "Rullst is serving a non-loopback address as development: the WAF only logs what it would refuse and HSTS is not sent over plain HTTP. Set RULLST_ENV=production (or staging) for a deployment; without RULLST_ENV, APP_ENV or [app].env, Rullst runs as development."
    } else {
        "Rullst is serving a non-loopback address as test: the WAF is off and HSTS is not sent over plain HTTP. Set RULLST_ENV=production (or staging) for a deployment."
    })
}

pub(super) fn resolve_hot_reload_token() -> Result<Arc<str>, ServerError> {
    let token = read_optional_environment_variable("RULLST_HMR_TOKEN")?.ok_or_else(|| {
        ServerError::HotReloadConfiguration(
            "RULLST_HMR_TOKEN is missing; start hot reload through `cargo rullst dev` or `cargo rullst dash`"
                .to_string(),
        )
    })?;
    if token.len() != 64 || !token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(ServerError::HotReloadConfiguration(
            "RULLST_HMR_TOKEN must contain exactly 64 hexadecimal characters".to_string(),
        ));
    }
    Ok(Arc::from(token))
}

pub(super) fn resolve_environment(
    config: &crate::config::RullstConfig,
    dotenv: &HashMap<String, String>,
) -> Result<crate::config::Environment, ServerError> {
    crate::server::project_settings::resolve_environment_for_startup(
        dotenv,
        config.app.env.as_deref(),
        config.app.behavior,
        cfg!(debug_assertions),
    )
}

/// Parses dotenv content with errors that never contain file content: dotenvy's
/// own parse error embeds the unparsed remainder, which can include secrets.
pub(in crate::server) fn parse_dotenv(
    content: &str,
) -> Result<HashMap<String, String>, ServerError> {
    crate::config::parse_dotenv_entries(content).map_err(ServerError::Configuration)
}

#[cfg(test)]
#[path = "environment_tests.rs"]
mod tests;
