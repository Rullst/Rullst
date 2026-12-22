### Changed

- `/studio/sql` guard (`rullst_studio::nl_sql::validate_read_only_sql`): a
  word of its keyword list is accepted where every engine can only read it as
  a name: qualified by a table, schema or quoted identifier with nothing in
  between (`builds.release`, `b.set`, `"b".lock`; not `b. release` or
  `1.into`), and the calls `REPLACE(`, `INSERT(` and `TRUNCATE(` with `(`
  straight after the name. A qualified word is read as a name whatever it
  is: `t.into` is a column and `s.load_file(...)` a function of schema `s`
  (functions are not vetted, as before). A word that only starts a statement
  of its own (`release`, `set`, `commit`, …) is accepted as an unqualified
  column too (`SELECT id, release FROM builds`), except where a statement
  could start. The words that act inside a query (`update`, `into`, `lock`,
  `outfile`, `load_file`, …) are refused unqualified as before, and the
  refusal now suggests qualifying or quoting the column.
