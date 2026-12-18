### Changed

- `cargo rullst upgrade` now rewrites `RULLST_CLI_VERSION` in
  `.github/workflows/*.yml|*.yaml` when the value is exactly the Rullst
  version the project used before, lists each rewrite in the plan, the report
  and the JSON document (`workflow_pins`), and backs the files up with the
  manifests. `V13-WORKFLOW-CLI-PIN` no longer reports a pin that already
  equals the target, and still reports every other pin for review ([#1008](https://github.com/Rullst/Rullst/issues/1008),
  [#1019](https://github.com/Rullst/Rullst/issues/1019)).
