### Fixed

- `MySqlSessionRegistry`: a revocation (`sign_out`, `revoke`, `revoke_token`,
  `revoke_session`, `revoke_other_sessions`, `revoke_all_sessions`) whose
  DELETE changed no row now looks for the sessions again. If some are still
  stored it deletes again, up to twice, and then returns
  `SessionRegistryError::Unavailable`. `revoke_all_sessions_on` looks once and
  returns the same error. A session that does not exist still answers
  `Ok(false)` or `Ok(0)`.
