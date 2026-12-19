### Changed

- `/studio/sql` guard (`rullst_studio::nl_sql::validate_read_only_sql`): a
  word of its keyword list is accepted where every engine can only read it as
  a name: qualified by a table, schema or quoted identifier with nothing in
  between (`builds.release`, `b.set`, `"b".lock`; not `b. release` or
  `1.into`), and the calls `REPLACE(`, `INSERT(` and `TRUNCATE(` with `(`
  straight after the name. A bare column of that name, every other listed
  word (`into`, `outfile`, `load_file`, …) and statements are refused as
  before, and the refusal now suggests qualifying or quoting the column.
