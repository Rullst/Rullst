### Fixed

- A `rustfmt` that `new`, `make:oauth`, `make:age-gate` and `make:privacy`
  stop at the 10-second limit is now stopped with every process it started.
  Only the program itself was killed before, so the real `rustfmt` behind a
  wrapper script (or, on Windows, behind rustup's proxy) kept running. On
  Windows, a process whose parent has already exited is not found. Ctrl-C ends
  them as well.
