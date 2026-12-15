### Fixed

- A tool that panicked inside `ToolRegistry::execute` unwound through the
  registry after its approval and call budget had been used, leaving an
  `Authorized` audit record with no outcome, which an operator could not tell
  from a process crash. The registry now catches the panic, records `Failed`
  and returns `ToolExecutionError::ExecutionFailed`. An application built with
  `panic = "abort"` still stops the process.
