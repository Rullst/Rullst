use crate::models::mutation_parts::saved_redis_effects;
use crate::models::{dirty_tracking, save_entrypoints};
use crate::parser::{EncryptedFieldKind, ParsedModel};
use proc_macro2::TokenStream;
use quote::quote;

#[cfg_attr(test, mutants::skip)]
pub fn generate_save_method(parsed: &ParsedModel) -> TokenStream {
    let name = &parsed.name;
    let table_name = &parsed.table_name;
    let normal_fields = &parsed.normal_fields;

    let hook_before_save = if !parsed.before_save.is_empty() {
        let method = syn::Ident::new(&parsed.before_save, name.span());
        quote! { rullst_orm::__transaction_access::run(self.#method()).await?; }
    } else {
        quote! {}
    };
    let hook_after_save = if !parsed.after_save.is_empty() {
        let method = syn::Ident::new(&parsed.after_save, name.span());
        quote! { rullst_orm::__transaction_access::run(self.#method()).await?; }
    } else {
        quote! {}
    };

    let scout_after_commit = if parsed.searchable {
        quote! {
            let event = rullst_orm::ModelCommittedEvent::new(
                #table_name,
                self.id,
                operation,
                self.__rullst_search_json(),
            );
            rullst_orm::after_commit(move || async move {
                if let Some(engine) = rullst_orm::scout::get_search_engine() {
                    let payload: rullst_orm::_serde_json::Value =
                        rullst_orm::_serde_json::from_str(&event.payload)
                            .map_err(|error| rullst_orm::Error::SerializationError(error.to_string()))?;
                    engine.update(event.table, event.id, payload).await?;
                }
                Ok(())
            }).await?;
        }
    } else {
        quote! {}
    };

    let mut insert_columns = vec![];
    let mut insert_placeholders = vec![];
    let mut bind_inserts = vec![];

    let mut update_sets = vec![];
    let mut bind_updates = vec![];
    // Only delete()/restore()/force_delete() change the soft-delete marker; a
    // stale handle must not undelete (or delete) its row through save().
    let soft_delete_column = parsed.soft_delete_column();

    // `#[orm(db_default)]` columns are left to the database: its DEFAULT on
    // INSERT, and the stored value (or a trigger) on UPDATE.
    for field_name in normal_fields
        .iter()
        .filter(|field| !parsed.db_default_fields.contains(field))
    {
        let field_name_str = field_name.to_string();
        if field_name_str != "id" {
            insert_columns.push(field_name_str.clone());
            insert_placeholders.push("?");
            let encrypted_kind = parsed
                .encrypted_fields
                .iter()
                .find(|field| field.name == *field_name)
                .map(|field| field.kind);
            let binding = match encrypted_kind {
                Some(EncryptedFieldKind::String) => quote! {
                    .bind(rullst_orm::privacy::encrypt_model_field(
                        &self.#field_name,
                        #table_name,
                        #field_name_str,
                    )?)
                },
                Some(EncryptedFieldKind::OptionalString) => quote! {
                    .bind(match self.#field_name.as_deref() {
                        Some(value) => Some(rullst_orm::privacy::encrypt_model_field(
                            value,
                            #table_name,
                            #field_name_str,
                        )?),
                        None => None,
                    })
                },
                // FromRow decodes `#[sqlx(json)]` through SQLx `Json`, so the
                // write encodes the value the same way.
                None => match parsed
                    .json_fields
                    .iter()
                    .find(|(field, _)| field == field_name)
                    .map(|(_, nullable)| *nullable)
                {
                    Some(false) => quote! {
                        .bind(rullst_orm::_sqlx::types::Json(self.#field_name.clone()))
                    },
                    Some(true) => quote! {
                        .bind(self.#field_name.clone().map(rullst_orm::_sqlx::types::Json))
                    },
                    // `__bind_field` sends a UTC instant as a DATETIME on
                    // MySQL/MariaDB and every other field as a clone.
                    None => quote! {
                        .bind({
                            use rullst_orm::__bind_field::{Instant as _, Unchanged as _};
                            (&rullst_orm::__bind_field::Field(&self.#field_name)).__rullst_encode()
                        })
                    },
                },
            };
            bind_inserts.push(binding.clone());

            if soft_delete_column != Some(field_name_str.as_str()) {
                update_sets.push(format!("{} = ?", field_name_str));
                bind_updates.push(binding);
            }
        }
    }
    if update_sets.is_empty() {
        update_sets.push("id = id".to_string());
    }

    // A model whose only persisted column is `id` inserts the defaults: no
    // dialect accepts an empty column list followed by `VALUES ()` except
    // MySQL/MariaDB, which in turn rejects `DEFAULT VALUES`.
    let (insert_returning_sql, insert_sql) = if insert_columns.is_empty() {
        (
            format!("INSERT INTO {table_name} DEFAULT VALUES RETURNING id"),
            format!("INSERT INTO {table_name} () VALUES ()"),
        )
    } else {
        let columns = insert_columns.join(", ");
        let placeholders = insert_placeholders.join(", ");
        (
            format!("INSERT INTO {table_name} ({columns}) VALUES ({placeholders}) RETURNING id"),
            format!("INSERT INTO {table_name} ({columns}) VALUES ({placeholders})"),
        )
    };
    let update_sets_str = update_sets.join(", ");

    let update_tenant_clause = if !parsed.tenant_column.is_empty() {
        format!(" AND {} = ?", parsed.tenant_column)
    } else {
        String::new()
    };
    let update_tenant_binding = if !parsed.tenant_column.is_empty() {
        let col_ident = syn::Ident::new(&parsed.tenant_column, name.span());
        quote! { .bind(self.#col_ident.clone()) }
    } else {
        quote! {}
    };
    // An UPDATE that matches no row (a row deleted since it was loaded) must
    // not report a successful save or run the update observers and effects.
    let update_tenant_result_check = if !parsed.tenant_column.is_empty() {
        quote! {
            if update_result.rows_affected() != 1 {
                return Err(rullst_orm::Error::Validation(
                    "record is outside the active tenant scope".to_string()
                ));
            }
        }
    } else {
        quote! {
            if update_result.rows_affected() == 0 {
                return Err(rullst_orm::Error::RecordNotFound);
            }
        }
    };

    let save_entrypoints = save_entrypoints::generate(parsed);
    let observer_trait = quote::format_ident!("{}Observer", name);
    let saved_redis_effects = saved_redis_effects(parsed);
    let capture_inserted = dirty_tracking::capture(parsed, &quote! { self });
    let full_row_update = quote! {
        for obs in &observers {
            rullst_orm::__transaction_access::run(obs.updating(self)).await?;
        }
        use rullst_orm::_sqlx::Execute;
        let mut final_sql = format!(
            "UPDATE {} SET {} WHERE id = ?{}",
            #table_name,
            #update_sets_str,
            #update_tenant_clause
        );
        if rullst_orm::Orm::driver()? == "postgres" {
            final_sql = rullst_orm::replace_placeholders(&final_sql);
        }
        if rullst_orm::schema::is_query_log_enabled() {
            rullst_orm::__stdout_line(::std::format_args!("[SQL Debug] {:?} | ID: {}", final_sql, self.id));
        }
        let query = rullst_orm::_sqlx::query(rullst_orm::_sqlx::AssertSqlSafe(final_sql.as_str()));
        let exec = query #(#bind_updates)*.bind(self.id) #update_tenant_binding;
        let timeout = rullst_orm::schema::get_query_timeout();
        let update_result = if let Some(t) = timeout {
            rullst_orm::_tokio::time::timeout(t, exec.execute(&mut *conn))
                .await
                .map_err(|_| rullst_orm::Error::DatabaseError("Query execution timed out".to_string()))??
        } else {
            exec.execute(&mut *conn).await?
        };
        #update_tenant_result_check
    };
    let update_branch = if parsed.snapshot_field.is_some() {
        dirty_tracking::tracked_update(
            parsed,
            &dirty_tracking::TrackedUpdate {
                assignments: &update_sets,
                bindings: &bind_updates,
                tenant_clause: &update_tenant_clause,
                tenant_binding: &update_tenant_binding,
                rows_check: &update_tenant_result_check,
            },
        )
    } else {
        full_row_update
    };

    quote! {
        #save_entrypoints

        /// Runs the save lifecycle on `conn`; `Ok(false)` when a tracked record
        /// had nothing to write and nothing ran after the `saving` observers.
        async fn save_with_tx_internal(
            &mut self,
            conn: &mut <rullst_orm::RullstDatabase as rullst_orm::_sqlx::Database>::Connection,
        ) -> Result<bool, rullst_orm::Error> {
            let is_new = self.id == 0;
            #hook_before_save
            let observers = {
                let list = Self::observers().read().unwrap_or_else(|poisoned| poisoned.into_inner());
                list.clone()
            };
            self.__rullst_save_observed(conn, is_new, observers, false).await
        }

        /// The save lifecycle after the `before_save` hook, with the observers
        /// read when the save started. `autocommit`: the save runs outside a
        /// transaction, so it must not send a second statement.
        async fn __rullst_save_observed(
            &mut self,
            conn: &mut <rullst_orm::RullstDatabase as rullst_orm::_sqlx::Database>::Connection,
            is_new: bool,
            observers: Vec<std::sync::Arc<dyn #observer_trait + Send + Sync>>,
            autocommit: bool,
        ) -> Result<bool, rullst_orm::Error> {
            for obs in &observers {
                rullst_orm::__transaction_access::run(obs.saving(self)).await?;
            }
            if self.id == 0 {
                for obs in &observers {
                    rullst_orm::__transaction_access::run(obs.creating(self)).await?;
                }
                let driver = rullst_orm::Orm::driver()?;
                if driver == "postgres" || driver == "sqlite" {
                    use rullst_orm::_sqlx::Execute;
                    let final_sql = if driver == "postgres" {
                        rullst_orm::replace_placeholders(#insert_returning_sql)
                    } else {
                        #insert_returning_sql.to_string()
                    };
                    if rullst_orm::schema::is_query_log_enabled() {
                        rullst_orm::__stdout_line(::std::format_args!("[SQL Debug] {:?}", final_sql));
                    }
                    let query = rullst_orm::_sqlx::query(rullst_orm::_sqlx::AssertSqlSafe(final_sql.as_str()));
                    let row = {
                        let exec = query #(#bind_inserts)*;
                        let timeout = rullst_orm::schema::get_query_timeout();
                        // Outside a transaction the statement commits when
                        // it finishes, which is after it returned this row,
                        // and a commit that fails undoes the insert. SQLx
                        // stops a `fetch_one` at the first row on SQLite
                        // (and on PostgreSQL through `Any`) and drops what
                        // follows, so the statement is read to its end.
                        let returned = async {
                            if autocommit {
                                exec.fetch_all(&mut *conn).await.and_then(|rows| {
                                    rows.into_iter().next().ok_or(rullst_orm::_sqlx::Error::RowNotFound)
                                })
                            } else {
                                exec.fetch_one(&mut *conn).await
                            }
                        };
                        if let Some(t) = timeout {
                            rullst_orm::_tokio::time::timeout(t, returned)
                                .await
                                .map_err(|_| rullst_orm::Error::DatabaseError("Query execution timed out".to_string()))??
                        } else {
                            returned.await?
                        }
                    };
                    self.id = rullst_orm::_sqlx::Row::try_get(&row, "id")?;
                } else {
                    use rullst_orm::_sqlx::Execute;
                    let final_sql = #insert_sql.to_string();
                    if rullst_orm::schema::is_query_log_enabled() {
                        rullst_orm::__stdout_line(::std::format_args!("[SQL Debug] {:?}", final_sql));
                    }
                    let query = rullst_orm::_sqlx::query(rullst_orm::_sqlx::AssertSqlSafe(final_sql.as_str()));
                    let result = {
                        let exec = query #(#bind_inserts)*;
                        let timeout = rullst_orm::schema::get_query_timeout();
                        if let Some(t) = timeout {
                            rullst_orm::_tokio::time::timeout(t, exec.execute(&mut *conn))
                                .await
                                .map_err(|_| rullst_orm::Error::DatabaseError("Query execution timed out".to_string()))??
                        } else {
                            exec.execute(&mut *conn).await?
                        }
                    };
                    self.id = {
                        use rullst_orm::database::QueryResultExt;
                        result.get_last_insert_id() as i32
                    }
                }
                #capture_inserted
                let futures = observers.iter().map(|obs| obs.created(&*self));
                rullst_orm::__transaction_access::run(rullst_orm::_futures::future::try_join_all(futures)).await?;
            } else {
                #update_branch
                let futures = observers.iter().map(|obs| obs.updated(&*self));
                rullst_orm::__transaction_access::run(rullst_orm::_futures::future::try_join_all(futures)).await?;
            }
            let futures = observers.iter().map(|obs| obs.saved(&*self));
            rullst_orm::__transaction_access::run(rullst_orm::_futures::future::try_join_all(futures)).await?;
            #hook_after_save
            let operation = if is_new {
                rullst_orm::ModelOperation::Created
            } else {
                rullst_orm::ModelOperation::Updated
            };
            #saved_redis_effects
            let event = rullst_orm::ModelCommittedEvent::new(
                #table_name,
                self.id,
                operation,
                self.to_json(),
            );
            rullst_orm::after_commit(move || async move {
                let futures = observers.iter().map(|observer| observer.committed(&event));
                rullst_orm::_futures::future::try_join_all(futures).await?;
                Ok(())
            }).await?;
            #scout_after_commit
            Ok(true)
        }
    }
}

#[cfg(test)]
mod tests {
    use syn::{DeriveInput, parse_quote};

    #[test]
    fn sqlx_json_fields_are_written_through_sqlx_json() {
        let input: DeriveInput = parse_quote! {
            struct Profile {
                id: i32,
                #[sqlx(json)]
                tags: Vec<String>,
                #[sqlx(json(nullable))]
                extra: Option<Preferences>,
                name: String,
            }
        };
        let parsed = crate::parser::parse(&input).expect("parse model");
        let generated = super::generate_save_method(&parsed).to_string();
        assert!(
            generated
                .contains(". bind (rullst_orm :: _sqlx :: types :: Json (self . tags . clone ()))")
        );
        assert!(generated.contains(
            ". bind (self . extra . clone () . map (rullst_orm :: _sqlx :: types :: Json))"
        ));
        assert!(generated.contains(
            "(& rullst_orm :: __bind_field :: Field (& self . name)) . __rullst_encode ()"
        ));
    }

    /// Plain fields go through `__bind_field`, which sends a UTC instant as a
    /// DATETIME on MySQL/MariaDB (the field type is only known after
    /// expansion, so every plain field takes the same path).
    #[test]
    fn plain_fields_are_written_through_the_pool_encoding() {
        let input: DeriveInput = parse_quote! {
            struct Event {
                id: i32,
                starts_at: DateTime<Utc>,
                ends_at: Option<DateTime<Utc>>,
            }
        };
        let parsed = crate::parser::parse(&input).expect("parse model");
        let generated = super::generate_save_method(&parsed).to_string();
        for field in ["starts_at", "ends_at"] {
            assert!(
                generated.contains(&format!(
                    "(& rullst_orm :: __bind_field :: Field (& self . {field})) . __rullst_encode ()"
                )),
                "{field}: {generated}"
            );
        }
        assert!(
            generated
                .contains("use rullst_orm :: __bind_field :: { Instant as _ , Unchanged as _ } ;")
        );
    }

    /// A statement outside a transaction commits after it returned the `id`,
    /// so only reading it to its end reports a commit that failed.
    #[test]
    fn an_insert_outside_a_transaction_is_read_to_its_end() {
        let inputs: [DeriveInput; 2] = [
            parse_quote! { #[orm(full_row_save)] struct Ledger { id: i32, code: String } },
            parse_quote! { struct Card { id: i32, code: String, #[sqlx(skip)] snapshot: RowSnapshot } },
        ];
        for input in inputs {
            let parsed = crate::parser::parse(&input).expect("parse model");
            let generated = super::generate_save_method(&parsed).to_string();
            let (_, insert) = generated
                .split_once("RETURNING id\"")
                .expect("the insert that returns its id");
            let (insert, _) = insert
                .split_once(
                    "self . id = rullst_orm :: _sqlx :: Row :: try_get (& row , \"id\") ? ;",
                )
                .expect("the returned id");
            let returned = "let returned = async { if autocommit { \
                exec . fetch_all (& mut * conn) . await . and_then (| rows | { \
                rows . into_iter () . next () . ok_or (rullst_orm :: _sqlx :: Error :: RowNotFound) }) } \
                else { exec . fetch_one (& mut * conn) . await } } ;";
            assert!(insert.contains(returned), "{insert}");
            assert!(
                insert.contains("rullst_orm :: _tokio :: time :: timeout (t , returned) . await"),
                "{insert}"
            );
            assert!(
                insert.ends_with("else { returned . await ? } } ; "),
                "{insert}"
            );
            assert_eq!(insert.matches("fetch_one").count(), 1, "{insert}");
        }
    }

    #[test]
    fn db_default_fields_are_left_to_the_database() {
        let input: DeriveInput = parse_quote! {
            struct Note {
                id: i32,
                title: String,
                #[orm(db_default)]
                created_at: Option<DateTime<Utc>>,
                updated_at: Option<DateTime<Utc>>,
            }
        };
        let parsed = crate::parser::parse(&input).expect("parse model");
        let generated = super::generate_save_method(&parsed).to_string();
        assert!(
            generated
                .contains("\"INSERT INTO notes (title, updated_at) VALUES (?, ?) RETURNING id\""),
            "{generated}"
        );
        assert!(
            generated.contains("\"INSERT INTO notes (title, updated_at) VALUES (?, ?)\""),
            "{generated}"
        );
        assert!(
            generated.contains("\"title = ?, updated_at = ?\""),
            "{generated}"
        );
        assert!(!generated.contains("self . created_at"), "{generated}");

        // Only database defaults: `DEFAULT VALUES`, like an id-only model.
        let input: DeriveInput = parse_quote! {
            struct Ping { id: i32, #[orm(db_default)] seen_at: Option<DateTime<Utc>> }
        };
        let parsed = crate::parser::parse(&input).expect("parse model");
        let generated = super::generate_save_method(&parsed).to_string();
        assert!(
            generated.contains("\"INSERT INTO pings DEFAULT VALUES RETURNING id\""),
            "{generated}"
        );
        assert!(generated.contains("\"id = id\""), "{generated}");
    }
}
