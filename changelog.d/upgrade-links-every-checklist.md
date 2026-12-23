### Fixed

- `cargo rullst upgrade` links the migration checklist of every release
  between the project's version (or `--from`) and the target. It linked only
  the first one and the 13.0 to 13.1 one, so a plan from 13.0.0-alpha.5 did not
  mention the checklists for rc.1, rc.2 and 13.0.0. `migration_guides` in the
  JSON report lists them too.
