### Added

- `rullst-orm` adds `TursoConfig::with_secure_defaults(bool)` and
  `TursoOrm::init_from_env_with_secure_defaults(bool)`, and `rullst-media`
  adds `S3Credentials::from_env_with_secure_defaults(bool)`. Passing
  `Environment::requires_secure_defaults()` refuses an unset or empty
  `TURSO_DATABASE_URL` or AWS key pair in staging and production while
  keeping explicit `mock_*` values and the existing 13.0 methods unchanged.
