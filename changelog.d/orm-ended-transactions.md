### Fixed

- `rullst-orm`: `Orm::init` with `sqlite:////absolute/path.db` created an empty
  file under the working directory instead of the absolute path, which SQLx
  then failed to open.
