### Changed

- `rullst-orm`: a direct `delete()`, `force_delete()`, `restore()`,
  `update_partial().save()`, `restore_revision()` and `save()` of an
  `#[orm(auditable)]` model no longer open a savepoint inside the transaction
  they open themselves, which a failure rolls back as a whole. Each call sends
  two fewer statements (`SAVEPOINT` and `RELEASE`), and `update_partial()` and
  `restore_revision()` four fewer. Called inside `Orm::transaction`, through a
  `*_with_tx` method or in `#[rullst_orm::test]`, each still runs in one
  savepoint of the caller's transaction, so a caught failure leaves the rest
  of it intact; the save inside `update_partial()` and `restore_revision()`
  now writes in that savepoint instead of opening a second one. Results,
  rollbacks, errors and post-commit callbacks are unchanged, except that when
  both the operation and its rollback fail, the error message names the
  transaction rollback. A direct `delete()` or auditable `save()`, and any
  `update_partial()` or `restore_revision()`, no longer records a nested
  `delete_with_tx`/`save_with_tx` query span.
