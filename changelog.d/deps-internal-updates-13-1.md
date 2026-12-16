### Changed

- Updated internal workspace dependencies (`jsonschema` `0.65.0`, `printpdf`
  `0.13.1`, `windows-sys` `0.101.0`) across the workspace and fuzz lockfiles
  and synchronized CI Action pins with the generated project workflows.
  `rullst-security`'s `JsonSchemaPolicy` validates with `jsonschema` 0.65.0
  instead of 0.61.2; that crate's fixes between the two (regular expressions,
  formats, `$ref` resolution) can change which request bodies a schema
  accepts, so run the application's schema tests.
