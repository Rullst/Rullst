//! `restore_revision()` and `restore_revision_with_tx()` of an
//! `#[orm(auditable)]` model.

use proc_macro2::TokenStream;
use quote::quote;

/// The revision restore methods: the direct call runs in its own transaction,
/// a call with the caller's transaction in one savepoint of it.
pub(super) fn generate(
    table_name: &str,
    lookup: &TokenStream,
    restored_after_fetch: &TokenStream,
) -> TokenStream {
    quote! {
        /// Restores one bounded update revision and records the compensating
        /// mutation under the active audit principal.
        pub async fn restore_revision(
            &self,
            audit_id: i32,
            reason: impl Into<String>,
        ) -> Result<Self, rullst_orm::Error> {
            rullst_orm::__transaction_access::ensure_allowed()?;
            let reason = reason.into();
            let scoped_transaction = rullst_orm::CURRENT_TX
                .try_with(|transaction| transaction.clone())
                .ok();
            if let Some(transaction) = scoped_transaction {
                let mut transaction = transaction.lock().await;
                if let Some(tx) = transaction.as_mut() {
                    rullst_orm::__transaction_access::ensure_open(tx).await?;
                    return self
                        .restore_revision_with_tx(tx, audit_id, reason)
                        .await;
                }
            }

            let mut transaction = rullst_orm::Orm::begin_transaction().await?;
            let post_commit = rullst_orm::post_commit::PostCommitScope::new();
            // The transaction is this call's own, so a failure rolls all of
            // it back and the restore needs no savepoint.
            let restore_result = post_commit
                .run(self.__rullst_restore_revision_in_tx(&mut transaction, audit_id, reason))
                .await;
            let restored = match restore_result {
                Ok(restored) => restored,
                Err(restore_error) => {
                    return match transaction.rollback().await {
                        Ok(()) => Err(restore_error),
                        Err(rollback_error) => Err(rullst_orm::Error::DatabaseError(format!(
                            "revision restore failed: {}; rollback also failed: {}",
                            restore_error,
                            rollback_error,
                        ))),
                    };
                }
            };
            transaction.commit().await?;
            post_commit.commit().await?;
            Ok(restored)
        }

        /// Restores one revision through a caller-owned transaction.
        pub async fn restore_revision_with_tx(
            &self,
            tx: &mut rullst_orm::db::Transaction<'_>,
            audit_id: i32,
            reason: impl Into<String>,
        ) -> Result<Self, rullst_orm::Error> {
            use rullst_orm::_sqlx::Acquire;
            let reason = reason.into();
            let mut savepoint = (&mut **tx).begin().await?;
            let restore_callbacks = rullst_orm::post_commit::PostCommitScope::new();
            let restore_result = restore_callbacks
                .run(self.__rullst_restore_revision_in_tx(&mut savepoint, audit_id, reason))
                .await;
            let restored = match restore_result {
                Ok(restored) => restored,
                Err(restore_error) => {
                    return match savepoint.rollback().await {
                        Ok(()) => Err(restore_error),
                        Err(rollback_error) => Err(rullst_orm::Error::DatabaseError(format!(
                            "revision restore failed: {}; savepoint rollback also failed: {}",
                            restore_error,
                            rollback_error,
                        ))),
                    };
                }
            };
            savepoint.commit().await?;
            restore_callbacks.promote_to_parent().await?;
            Ok(restored)
        }

        /// Restores one revision in `tx` without a savepoint.
        async fn __rullst_restore_revision_in_tx(
            &self,
            tx: &mut rullst_orm::db::Transaction<'_>,
            audit_id: i32,
            reason: String,
        ) -> Result<Self, rullst_orm::Error> {
            let revision = rullst_orm::audit::load_restorable_revision_with_tx(
                tx,
                audit_id,
                #table_name,
                self.id,
            )
            .await?;

            #lookup
            let current_model = current_row.ok_or(rullst_orm::Error::RecordNotFound)?;
            let current_json = current_model.__rullst_cache_json_value()
                .map_err(|error| rullst_orm::Error::SerializationError(error.to_string()))?;
            let restored_json = rullst_orm::audit::apply_reverse_patch(
                current_json,
                revision.restore_patch(),
            )?;
            let mut restored = Self::from_json_value(restored_json)
                .map_err(|error| rullst_orm::Error::SerializationError(error.to_string()))?;
            if restored.id != self.id {
                return Err(rullst_orm::Error::Validation(
                    "audit revision attempted to change the model identity".to_string(),
                ));
            }
            // The patch matches stored values; the save lifecycle then
            // expects the representation every read returns.
            #restored_after_fetch
            let restore_context = rullst_orm::audit::current_audit_context()
                .ok_or_else(|| rullst_orm::Error::Validation(
                    "revision restore requires an active audit context".to_string(),
                ))?
                .for_revision_restore(audit_id, reason)?;
            // The enclosing transaction or savepoint rolls back as a
            // whole, and a failure discards `restored`.
            rullst_orm::audit::with_audit_context(
                restore_context,
                restored.__rullst_save_without_savepoint(tx),
            )
            .await?;
            Ok(restored)
        }
    }
}
