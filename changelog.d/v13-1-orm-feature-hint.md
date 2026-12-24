### Fixed

- **`cargo rullst`:** in a project whose `rullst` dependency does not enable `orm`, such as a `--no-database` starter, `make:model`, `make:resource`, `make:migration`, `generate:models` and the `db:*` commands say which features to add to `Cargo.toml`. The generated code failed to compile without naming the feature.
