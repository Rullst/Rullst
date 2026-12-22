pub mod ai_ops;
mod autocommit_save;
pub mod column_enum;
pub mod crud_ops;
pub mod delete_ops;
pub(crate) mod dirty_tracking;
pub mod from_row;
pub mod json_ops;
mod mutation_parts;
pub mod query_ops;
pub mod redis_ops;
mod revision_restore;
mod row_lookup;
mod save_docs;
mod save_entrypoints;
mod trash_ops;
pub mod update_builder;

use crate::parser::{EncryptedFieldKind, ParsedEncryptedField, ParsedModel};
use proc_macro2::TokenStream;
use quote::quote;

pub use ai_ops::generate_ai_methods;
pub use column_enum::generate_column_enum;
pub use crud_ops::generate_save_method;
pub use delete_ops::generate_delete_methods;
pub use json_ops::generate_json_methods;
pub use query_ops::{generate_query_methods, generate_search_method};
pub use redis_ops::generate_redis_hash_methods;
pub use update_builder::generate_update_builder;

/// Replaces the ciphertext of one `#[orm(encrypted)]` field of `target` with
/// its plaintext, returning the decryption error.
pub(crate) fn decrypt_field(
    table_name: &str,
    field: &ParsedEncryptedField,
    target: &TokenStream,
) -> TokenStream {
    let field_name = &field.name;
    let column_name = field_name.to_string();
    match field.kind {
        EncryptedFieldKind::String => quote! {
            #target.#field_name = rullst_orm::privacy::decrypt_model_field(
                &#target.#field_name,
                #table_name,
                #column_name,
            )?;
        },
        EncryptedFieldKind::OptionalString => quote! {
            if let Some(encrypted_value) = #target.#field_name.as_deref() {
                #target.#field_name = Some(rullst_orm::privacy::decrypt_model_field(
                    encrypted_value,
                    #table_name,
                    #column_name,
                )?);
            }
        },
    }
}

impl ParsedModel {
    /// The soft-delete marker column, when the model uses soft deletes.
    pub fn soft_delete_column(&self) -> Option<&str> {
        self.soft_delete
            .as_ref()
            .filter(|_| self.has_soft_deletes)
            .map(|config| config.column.as_str())
    }
}

pub fn generate(parsed: &ParsedModel, relationship_methods: &[TokenStream]) -> TokenStream {
    let name = &parsed.name;
    let table_name = &parsed.table_name;
    let builder_name = quote::format_ident!("{}QueryBuilder", name);
    let observer_trait_name = quote::format_ident!("{}Observer", name);

    let enum_def = generate_column_enum(parsed);
    let json_methods = generate_json_methods(parsed);
    let search_method = generate_search_method(parsed, &builder_name);
    let save_method = generate_save_method(parsed);
    let delete_methods = generate_delete_methods(parsed);
    let trash_methods = trash_ops::generate(parsed);
    let query_methods = generate_query_methods(parsed, &builder_name);
    let (update_builder_struct, update_builder_method) = generate_update_builder(parsed);
    let redis_methods = generate_redis_hash_methods(parsed);
    let ai_methods = generate_ai_methods(parsed);
    let tracking_methods =
        dirty_tracking::generate_methods(parsed, &save_entrypoints::tenant_prepare(parsed));
    let tenant_scoped = !parsed.tenant_column.is_empty();
    let decrypt_encrypted_fields = parsed
        .encrypted_fields
        .iter()
        .map(|field| decrypt_field(table_name, field, &quote! { self }));

    quote! {
        #enum_def
        #update_builder_struct

        #ai_methods

        #[rullst_orm::async_trait]
        impl rullst_orm::RullstModel for #name {
            fn table_name() -> &'static str {
                #table_name
            }
        }

        impl #name {
            /// Whether generated query-cache entries are partitioned by tenant.
            #[doc(hidden)]
            pub const __RULLST_TENANT_SCOPED_CACHE: bool = #tenant_scoped;

            #(#relationship_methods)*

            fn __rullst_decrypt_encrypted_fields(&mut self) -> Result<(), rullst_orm::Error> {
                #(#decrypt_encrypted_fields)*
                Ok(())
            }

            #json_methods

            pub fn observe(observer: std::sync::Arc<dyn #observer_trait_name + Send + Sync>) {
                let list = Self::observers();
                let mut writer = list.write().unwrap_or_else(|poisoned| poisoned.into_inner());
                writer.push(observer);
            }

            fn observers() -> &'static std::sync::RwLock<Vec<std::sync::Arc<dyn #observer_trait_name + Send + Sync>>> {
                static LIST: std::sync::OnceLock<std::sync::RwLock<Vec<std::sync::Arc<dyn #observer_trait_name + Send + Sync>>>> = std::sync::OnceLock::new();
                LIST.get_or_init(|| std::sync::RwLock::new(vec![]))
            }

            #search_method
            #query_methods

            #update_builder_method

            #save_method
            #tracking_methods
            #delete_methods
            #trash_methods

            #redis_methods
        }
    }
}

#[cfg(test)]
mod tests {
    use syn::{DeriveInput, parse_quote};

    fn generated(input: DeriveInput) -> String {
        let parsed = crate::parser::parse(&input).expect("parse model");
        super::generate(&parsed, &[]).to_string()
    }

    #[test]
    fn only_tenant_models_partition_their_query_cache() {
        let tenant = generated(parse_quote! {
            #[orm(tenant_column = "tenant_id")]
            struct Post { id: i32, tenant_id: String }
        });
        assert!(tenant.contains("pub const __RULLST_TENANT_SCOPED_CACHE : bool = true ;"));
        let global = generated(parse_quote! { struct Post { id: i32 } });
        assert!(global.contains("pub const __RULLST_TENANT_SCOPED_CACHE : bool = false ;"));
    }
}
