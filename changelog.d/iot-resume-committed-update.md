### Fixed

- `rullst-iot`: a power loss after an OTA update's rollback counter was
  committed and before the bootloader selected the new bank left the device on
  the old firmware, with an update that every check then refused as a
  rollback; only a newer signed update could follow.
  `OtaManager::resume_committed_update` (new) verifies that same update again,
  image included, and the commit then returns its receipt without another
  counter transition. It needs a `RollbackCounterStore` that also records the
  committed manifest: implement the new defaulted methods
  `compare_and_set_with_manifest` and `load_committed_manifest`. Any other
  manifest with the same counter is still refused
  (`OtaError::NotTheCommittedUpdate`), and a store without the new methods
  works as before.
- `rullst-iot`: the retry of an OTA commit whose outcome was unknown returned
  a receipt also when another manager had meanwhile committed a different
  image with the same counter. With a store that records the committed manifest
  it is now refused; a store with the counter alone cannot tell the two apart
  and keeps the earlier result.
