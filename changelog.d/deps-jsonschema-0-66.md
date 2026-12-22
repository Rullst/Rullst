### Changed

- `rullst-security`'s `JsonSchemaPolicy` validates with `jsonschema` 0.66.1
  (0.65.0 in 13.1.0-rc.1), whose regular expression engine, `fancy-regex`,
  moves from 0.20.2 to 0.21.0. Its release notes list no change to JSON
  validation results other than a `pattern` with a backreference to a
  repeated group, such as `(a+)+\1`, which now sees the group's last
  repetition; run the application's schema tests if a schema uses one.
