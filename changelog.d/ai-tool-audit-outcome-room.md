### Fixed

- When a `DurableToolAuditTrail` had room for only one more record (its 4,096
  record quota or its byte quota), `ToolRegistry::execute` recorded
  `Authorized`, ran the tool, possibly a destructive or financial one, and then
  failed with `ToolExecutionError::OutcomeUnaudited` because the outcome no
  longer fit. Recording `Authorized` now keeps room for the outcome (one
  record, and as many bytes as the `Authorized` record), and other records are
  accepted only outside that room, so a full quota refuses the call with
  `ToolExecutionError::AuditUnavailable` before the tool runs and the approval
  stays available for a retry.
