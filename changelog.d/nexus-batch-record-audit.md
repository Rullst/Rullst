### Added

- `rullst-nexus`: `Nexus::with_required_record_audit` (and
  `NexusAuditPolicy::RequiredPerRecord`). As `with_required_audit`, and a
  batch delete or deactivation writes one audit row for each record it
  matched, with that record's key, in the batch's transaction (a record that
  was already inactive is matched too). A batch with a key that the audit
  cannot hold is refused.
  `with_required_audit` still records a batch as one row with a count, which
  does not say which records it matched.
