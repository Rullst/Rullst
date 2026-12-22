### Added

- `rullst-auth`: `SharedPasskeyAuth::with_one_pending_per_binding()` keeps at most one pending shared passkey ceremony per binding and kind: starting a registration or authentication removes that binding's earlier pending one of the same kind, whose challenge is then rejected, in the same transaction as the insertion. It is off by default. `PostgresCeremonyStore` supports it; a custom `PasskeyCeremonyStore` opts in by implementing the new `issue_replacing` and `replaces_pending_per_binding` methods, whose defaults refuse with `PasskeyCeremonyError::Configuration`.
