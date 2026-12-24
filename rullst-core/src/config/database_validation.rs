//! Validation of the pool settings of the `[database]` table.

use super::{ConfigError, DatabaseConfig};

/// Largest `[database] query_timeout_seconds`: one day, the bound
/// `rullst_orm::OrmConfig::with_query_timeout_seconds` applies.
const MAX_QUERY_TIMEOUT_SECS: u64 = 86_400;

impl DatabaseConfig {
    /// Checks the ranges of `max_connections` (at least 1) and
    /// `query_timeout_seconds` (0 to 86,400); the error names the setting.
    /// [`RullstConfig::validate`](super::RullstConfig::validate) runs it.
    /// Added in 13.1.0-rc.2.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.max_connections == Some(0) {
            return Err(ConfigError::InvalidDatabaseConfiguration(
                "[database] max_connections must be at least 1".to_string(),
            ));
        }
        if self
            .query_timeout_seconds
            .is_some_and(|secs| secs > MAX_QUERY_TIMEOUT_SECS)
        {
            return Err(ConfigError::InvalidDatabaseConfiguration(format!(
                "[database] query_timeout_seconds must be 0 (off) to {MAX_QUERY_TIMEOUT_SECS}"
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::super::{ConfigError, RullstConfig};

    fn parse(toml: &str) -> RullstConfig {
        RullstConfig::from_toml(toml).expect("valid TOML")
    }

    #[test]
    fn absent_keys_keep_the_pool_size_and_the_query_timeout() {
        let config = parse("[database]\nurl = \"sqlite://db.sqlite\"\n");
        assert_eq!(config.database.max_connections, None);
        assert_eq!(config.database.query_timeout_seconds, None);
        assert_eq!(config.database.single_statement_save, None);
        assert!(config.validate().is_ok());
        let debug = format!("{:?}", config.database);
        assert!(debug.contains("max_connections: None"), "{debug}");
        assert!(debug.contains("query_timeout_seconds: None"), "{debug}");
        assert!(debug.contains("single_statement_save: None"), "{debug}");
    }

    #[test]
    fn the_single_statement_save_is_a_boolean() {
        for enabled in [true, false] {
            let config = parse(&format!(
                "[database]\nquery_timeout_seconds = 0\nsingle_statement_save = {enabled}\n"
            ));
            assert_eq!(config.database.single_statement_save, Some(enabled));
            assert_eq!(config.validate(), Ok(()));
        }
        for value in ["\"true\"", "1", "\"yes\""] {
            let toml = format!("[database]\nsingle_statement_save = {value}\n");
            assert!(
                matches!(RullstConfig::from_toml(&toml), Err(ConfigError::Parse(_))),
                "{toml}"
            );
        }
    }

    #[test]
    fn values_in_range_are_accepted_at_their_bounds() {
        for (max_connections, secs) in [(1, 0), (1, 1), (64, 86_400), (u32::MAX, 30)] {
            let config = parse(&format!(
                "[database]\nmax_connections = {max_connections}\nquery_timeout_seconds = {secs}\n"
            ));
            assert_eq!(config.database.max_connections, Some(max_connections));
            assert_eq!(config.database.query_timeout_seconds, Some(secs));
            assert_eq!(config.validate(), Ok(()), "{max_connections} {secs}");
        }
    }

    #[test]
    fn values_out_of_range_name_the_setting() {
        let error = parse("[database]\nmax_connections = 0\n").validate();
        assert_eq!(
            error,
            Err(ConfigError::InvalidDatabaseConfiguration(
                "[database] max_connections must be at least 1".to_string()
            ))
        );
        let error = parse("[database]\nquery_timeout_seconds = 86401\n")
            .database
            .validate();
        assert_eq!(
            error,
            Err(ConfigError::InvalidDatabaseConfiguration(
                "[database] query_timeout_seconds must be 0 (off) to 86400".to_string()
            ))
        );
        // Negative or fractional values are not integers of the key's type.
        for toml in [
            "[database]\nmax_connections = -1\n",
            "[database]\nmax_connections = 4294967296\n",
            "[database]\nquery_timeout_seconds = -1\n",
            "[database]\nquery_timeout_seconds = 1.5\n",
        ] {
            assert!(
                matches!(RullstConfig::from_toml(toml), Err(ConfigError::Parse(_))),
                "{toml}"
            );
        }
    }
}
