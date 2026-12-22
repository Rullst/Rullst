### Added

- `rullst-ai`: `DurableToolAuditTrail::discard_torn_tail` and
  `DurableRagAuditTrail::discard_torn_tail` remove an append that a crash or
  power loss cut short, so the audit file opens again without a manual edit.
  They remove only what follows the last complete record, return its size, and
  refuse any other defect. Opening still fails closed on such a file.
