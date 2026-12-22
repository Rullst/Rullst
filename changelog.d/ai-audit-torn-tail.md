### Added

- `rullst-ai`: `DurableToolAuditTrail::discard_torn_tail` and
  `DurableRagAuditTrail::discard_torn_tail` remove an append that a crash or
  power loss cut short, so the audit file opens again without a manual edit.
  They remove at most one unfinished record, put back a missing newline after
  an intact last record, refuse any other defect, and return what they did as
  `DurableAuditRepair`.
  While a trail has the file open they fail with the new
  `DurableAuditError::InUse`; trails of 13.0 and 13.1.0-rc.1 do not take the
  file lock this uses outside Windows. Opening still fails closed on such a
  file.
