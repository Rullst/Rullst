use crate::parser::ParsedModel;
use crate::query_span::instrument_query;
use proc_macro2::TokenStream;
use quote::quote;

pub(super) fn generate(parsed: &ParsedModel) -> TokenStream {
    let name = &parsed.name;
    let table_name = &parsed.table_name;
    let tenant_prepare = tenant_prepare(parsed);
    let (policy_create, policy_update) = policy_checks(parsed);
    let save_doc = if parsed.snapshot_field.is_some() {
        super::save_docs::TRACKED_SAVE_DOC
    } else {
        super::save_docs::SAVE_DOC
    };
    let (keep_snapshot, restore_snapshot) = super::dirty_tracking::snapshot_guard(parsed);
    let guards = SaveGuards {
        clean_return: super::dirty_tracking::clean_save_return(parsed),
        keep_snapshot,
        restore_snapshot,
    };

    let save_without_savepoint = save_without_savepoint(name, table_name, &guards.clean_return);

    if !parsed.auditable {
        let (keep_snapshot, restore_snapshot) = super::dirty_tracking::snapshot_guard(parsed);
        let autocommit = super::autocommit_save::generate(
            parsed,
            &tenant_prepare,
            &keep_snapshot,
            &restore_snapshot,
        );
        // The whole transaction rolls back on error, so no savepoint.
        let save_body = instrument_query(
            name,
            table_name,
            "save",
            &[],
            guards.managed_save(
                &autocommit.attempt,
                quote! { self.__rullst_save_in_tx(&mut transaction) },
                "save failed",
            ),
        );
        let autocommit_methods = autocommit.methods;
        let save_with_tx_body = instrument_query(
            name,
            table_name,
            "save_with_tx",
            &[],
            guards.savepoint_save(
                quote! { self.__rullst_save_in_tx(&mut savepoint) },
                "save failed",
            ),
        );
        return quote! {
            #[doc = #save_doc]
            pub async fn save(&mut self) -> Result<(), rullst_orm::Error> {
                #save_body
            }

            /// Saves through a caller-owned transaction.
            ///
            /// The write runs in a savepoint: if a hook, observer or policy fails,
            /// the savepoint is rolled back, `id` is restored and the error is
            /// returned, so the caller's transaction can continue without it.
            /// Strict post-commit effects require this transaction to be managed by
            /// `Orm::transaction`; a raw SQLx transaction cannot expose its later
            /// commit decision to the ORM.
            pub async fn save_with_tx(&mut self, tx: &mut rullst_orm::db::Transaction<'_>) -> Result<(), rullst_orm::Error> {
                #save_with_tx_body
            }

            #autocommit_methods

            async fn __rullst_save_in_tx(&mut self, tx: &mut rullst_orm::db::Transaction<'_>) -> Result<(), rullst_orm::Error> {
                let is_new = self.id == 0;
                #tenant_prepare
                if is_new {
                    #policy_create
                } else {
                    #policy_update
                }
                self.save_with_tx_internal(&mut **tx).await.map(|_| ())
            }

            #save_without_savepoint
        };
    }

    let pre_image = super::row_lookup::locked_row(parsed, &quote::format_ident!("old_row"));
    let revision_lookup =
        super::row_lookup::locked_row(parsed, &quote::format_ident!("current_row"));
    // save() never writes the soft-delete marker, so the audited post-state
    // (and the handle) take the stored marker instead of a stale one.
    let soft_delete_sync = parsed.soft_delete_column().map(|column| {
        let column = syn::Ident::new(column, parsed.name.span());
        quote! {
            if let Some(old_model) = old_model_for_audit.as_ref() {
                self.#column = old_model.#column.clone();
            }
        }
    });
    let before_tx = audit_before_tx(&pre_image, soft_delete_sync);
    let after_tx = audit_after_tx(table_name);
    let restored_after_fetch =
        super::update_builder::after_fetch_hook(parsed, &quote::format_ident!("restored"));
    let revision_restore =
        super::revision_restore::generate(table_name, &revision_lookup, &restored_after_fetch);

    // The whole transaction rolls back on error, so no savepoint.
    let save_body = instrument_query(
        name,
        table_name,
        "save",
        &[],
        guards.managed_save(
            &TokenStream::new(),
            quote! { self.__rullst_save_in_tx(&mut transaction) },
            "auditable save failed",
        ),
    );
    let save_with_tx_body = instrument_query(
        name,
        table_name,
        "save_with_tx",
        &[],
        guards.savepoint_save(
            quote! { self.__rullst_save_in_tx(&mut savepoint) },
            "auditable save failed",
        ),
    );

    quote! {
        #[doc = #save_doc]
        pub async fn save(&mut self) -> Result<(), rullst_orm::Error> {
            #save_body
        }

        /// Saves through a caller-owned transaction.
        ///
        /// Strict post-commit effects require this transaction to be managed by
        /// `Orm::transaction`; a raw SQLx transaction cannot expose its later
        /// commit decision to the ORM.
        pub async fn save_with_tx(&mut self, tx: &mut rullst_orm::db::Transaction<'_>) -> Result<(), rullst_orm::Error> {
            #save_with_tx_body
        }

        async fn __rullst_save_in_tx(&mut self, tx: &mut rullst_orm::db::Transaction<'_>) -> Result<(), rullst_orm::Error> {
            let is_new = self.id == 0;
            #tenant_prepare
            if is_new {
                #policy_create
            } else {
                #policy_update
            }
            #before_tx
            // An unchanged tracked record wrote nothing to audit.
            if self.save_with_tx_internal(&mut **tx).await? {
                #after_tx
            }
            Ok(())
        }

        #save_without_savepoint

        #revision_restore
    }
}

/// The dirty-tracking pieces both save entrypoints share: the early return of
/// an unchanged tracked record, and keeping and restoring its snapshot.
struct SaveGuards {
    clean_return: TokenStream,
    keep_snapshot: TokenStream,
    restore_snapshot: TokenStream,
}

impl SaveGuards {
    /// `save()`: joins the task's managed transaction (through `save_with_tx`),
    /// otherwise runs `autocommit` (a save that may return without a
    /// transaction), then `write`, a future that saves into `transaction`, in
    /// a new transaction that commits only when it succeeds. A failed write or
    /// COMMIT restores `id` and the snapshot; `failure` starts the error
    /// message of a failed rollback.
    fn managed_save(
        &self,
        autocommit: &TokenStream,
        write: TokenStream,
        failure: &str,
    ) -> TokenStream {
        let Self {
            clean_return,
            keep_snapshot,
            restore_snapshot,
        } = self;
        let rollback_failed = format!("{failure}: {{}}; rollback also failed: {{}}");
        quote! {
            rullst_orm::__transaction_access::ensure_allowed()?;
            #clean_return
            let scoped_transaction = rullst_orm::CURRENT_TX
                .try_with(|transaction| transaction.clone())
                .ok();
            if let Some(transaction) = scoped_transaction {
                let mut transaction = transaction.lock().await;
                if let Some(tx) = transaction.as_mut() {
                    rullst_orm::__transaction_access::ensure_open(tx).await?;
                    return self.save_with_tx(tx).await;
                }
            }

            #autocommit
            let original_id = self.id;
            #keep_snapshot
            let mut transaction = rullst_orm::Orm::begin_transaction().await?;
            let post_commit = rullst_orm::post_commit::PostCommitScope::new();
            let save_result = post_commit
                .run(#write)
                .await;
            if let Err(save_error) = save_result {
                self.id = original_id;
                #restore_snapshot
                return match transaction.rollback().await {
                    Ok(()) => Err(save_error),
                    Err(rollback_error) => Err(rullst_orm::Error::DatabaseError(format!(
                        #rollback_failed,
                        save_error,
                        rollback_error,
                    ))),
                };
            }
            // A failed COMMIT persisted nothing: keep the handle new so a
            // retry inserts instead of updating a row that never existed.
            if let Err(commit_error) = transaction.commit().await {
                self.id = original_id;
                #restore_snapshot
                return Err(rullst_orm::Error::from(commit_error));
            }
            post_commit.commit().await
        }
    }

    /// `save_with_tx()`: runs `write`, a future that saves into `savepoint`,
    /// in a savepoint of the caller's transaction, so a failed write rolls
    /// back only itself and restores `id` and the snapshot. Its post-commit
    /// callbacks move to the enclosing scope once the savepoint is released.
    fn savepoint_save(&self, write: TokenStream, failure: &str) -> TokenStream {
        let Self {
            clean_return,
            keep_snapshot,
            restore_snapshot,
        } = self;
        let rollback_failed = format!("{failure}: {{}}; savepoint rollback also failed: {{}}");
        quote! {
            use rullst_orm::_sqlx::Acquire;
            #clean_return
            let original_id = self.id;
            #keep_snapshot
            let mut savepoint = (&mut **tx).begin().await?;
            let operation_callbacks = rullst_orm::post_commit::PostCommitScope::new();
            let save_result = operation_callbacks
                .run(#write)
                .await;
            if let Err(save_error) = save_result {
                self.id = original_id;
                #restore_snapshot
                return match savepoint.rollback().await {
                    Ok(()) => Err(save_error),
                    Err(rollback_error) => Err(rullst_orm::Error::DatabaseError(format!(
                        #rollback_failed,
                        save_error,
                        rollback_error,
                    ))),
                };
            }
            if let Err(release_error) = savepoint.commit().await {
                self.id = original_id;
                #restore_snapshot
                return Err(rullst_orm::Error::from(release_error));
            }
            operation_callbacks.promote_to_parent().await?;
            Ok(())
        }
    }
}

/// `__rullst_save_without_savepoint()`: `save_with_tx()` without its
/// savepoint, nor its restored `id` and snapshot, for a model that a failure
/// discards (the reloaded row of `update_partial()`, the row of
/// `restore_revision()`), inside a write whose transaction or savepoint rolls
/// back as a whole.
///
/// It records the `save_with_tx` query span that the call it replaces
/// recorded: these two operations have no span of their own, so it is their
/// only one, and the development dashboard and the monitor count them by it.
fn save_without_savepoint(
    name: &proc_macro2::Ident,
    table_name: &str,
    clean_return: &TokenStream,
) -> TokenStream {
    let body = instrument_query(
        name,
        table_name,
        "save_with_tx",
        &[],
        quote! {
            #clean_return
            self.__rullst_save_in_tx(tx).await
        },
    );
    quote! {
        async fn __rullst_save_without_savepoint(&mut self, tx: &mut rullst_orm::db::Transaction<'_>) -> Result<(), rullst_orm::Error> {
            #body
        }
    }
}

pub(super) fn tenant_prepare(parsed: &ParsedModel) -> TokenStream {
    if parsed.tenant_column.is_empty() {
        return quote! {};
    }

    let name = &parsed.name;
    let table_name = &parsed.table_name;
    let column = syn::Ident::new(&parsed.tenant_column, name.span());
    quote! {
        let tenant = rullst_orm::tenant::get_tenant_id().ok_or_else(|| {
            rullst_orm::Error::Validation(format!(
                "tenant context is required to save `{}`",
                #table_name
            ))
        })?;
        self.#column = tenant.try_into().map_err(|_| {
            rullst_orm::Error::Validation(format!(
                "tenant context type does not match `{}.{}`",
                #table_name,
                stringify!(#column)
            ))
        })?;
    }
}

fn policy_checks(parsed: &ParsedModel) -> (TokenStream, TokenStream) {
    if parsed.policy.is_empty() {
        return (quote! {}, quote! {});
    }

    let policy = syn::Ident::new(&parsed.policy, parsed.name.span());
    (
        quote! {
            if !rullst_orm::__transaction_access::run(<#policy as rullst_orm::Policy<Self>>::can_create(self)).await? {
                return Err(rullst_orm::Error::Validation("Policy prevents creation of this record".to_string()));
            }
        },
        quote! {
            if !rullst_orm::__transaction_access::run(<#policy as rullst_orm::Policy<Self>>::can_update(self)).await? {
                return Err(rullst_orm::Error::Validation("Policy prevents updating this record".to_string()));
            }
        },
    )
}

/// Reads the audit pre-image locked, so a concurrent writer cannot change the
/// row between this read and the full-row UPDATE that the diff describes.
fn audit_before_tx(pre_image: &TokenStream, soft_delete_sync: Option<TokenStream>) -> TokenStream {
    quote! {
        let old_model_for_audit = if is_new {
            None
        } else {
            #pre_image
            old_row
        };
        #soft_delete_sync
    }
}

fn audit_after_tx(table_name: &str) -> TokenStream {
    quote! {
        if is_new {
            rullst_orm::audit::log_audit_with_tx(
                tx,
                #table_name,
                self.id,
                "created",
                None,
                Some(self.to_json())
            ).await?;
        } else if let Some(old_model) = old_model_for_audit {
            let redacted_changes = self.__rullst_redacted_changes(&old_model);
            rullst_orm::audit::log_audit_diff_redacted_with_tx(
                tx,
                #table_name,
                self.id,
                "updated",
                &old_model.to_json(),
                &self.to_json(),
                &redacted_changes,
            ).await?;
        }
    }
}

#[cfg(test)]
#[path = "save_entrypoints_tests.rs"]
mod tests;
