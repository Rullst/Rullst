### Fixed

- `V13-CLI-AI-REMOVED` reported every workflow or script line that mentioned
  `cargo rullst footprint` or `cargo rullst ai`, including comments, step
  `name:` values and `echo`/`printf` text. It now reports only the parts of a
  line that run commands ([#1014](https://github.com/Rullst/Rullst/issues/1014)).
