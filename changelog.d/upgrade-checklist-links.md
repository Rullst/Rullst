### Fixed

- `cargo rullst upgrade` linked a 13.0 project to the table of changes from
  12.1.0, and a 13.0.0-rc.2 (or later release candidate) project to the
  rc.1 to rc.2 checklist. A 13.0.0-rc.2 project now gets "Upgrading an rc.2
  application to 13.0.0", and a 13.0 project (or a 13.1 prerelease)
  upgrading to 13.1 or later also gets "Upgrading a 13.0 application to
  13.1", in the plan (`Then:`), the report and the JSON document, whose new
  `migration_guides` lists every linked section in reading order ([#1006](https://github.com/Rullst/Rullst/issues/1006),
  [#1010](https://github.com/Rullst/Rullst/issues/1010)).
