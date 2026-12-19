### Changed

- When `cargo rullst upgrade` hides the findings of rules introduced before
  the project's version, the plan now names each hidden rule with its count
  (`findings hidden: 29, by rule: V13-TEXT-TIMESTAMPS 1, …`), and the JSON
  document adds `rule_selection.hidden_by_rule`; `--all-rules` shows them
  ([#1011](https://github.com/Rullst/Rullst/issues/1011)).
