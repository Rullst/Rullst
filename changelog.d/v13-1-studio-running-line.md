### Fixed

- **Studio:** `run_studio` prints `Rullst Studio running on http://…` once it listens there. The starters printed that line themselves before Studio had started, so it also appeared when the port was in use or Studio refused to start; new projects no longer do. In an existing project the line now appears twice: delete the `println!` in `src/main.rs`.
