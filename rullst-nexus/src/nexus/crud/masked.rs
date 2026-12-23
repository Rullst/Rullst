//! Edit forms and record links under Core's response masking.
//!
//! With `[security] enable_pii_masking` the browser receives asterisks
//! instead of e-mail addresses and long numbers, in the edit form's values
//! and in record keys. What comes back must not replace the stored value or
//! name another record.

use axum::{extract::Request, middleware::Next, response::Response};
use rullst_core::security::{MaskedInput, PiiMasking};

use super::form::{RecordFormError, load_record, stored_value};
use super::input::FormInputError;
use crate::nexus::types::{FieldKind, FieldMeta, RegistryEntry};

tokio::task_local! {
    /// Set for the panel's routes, whose public handlers keep their signature.
    static MASKING: Option<PiiMasking>;
}

/// Runs the panel's handlers with the request's masking state.
pub(crate) async fn provide_masking(request: Request, next: Next) -> Response {
    let masking = request.extensions().get::<PiiMasking>().copied();
    MASKING.scope(masking, next.run(request)).await
}

/// The masking of the current request's response, if any.
fn current() -> Option<PiiMasking> {
    MASKING.try_with(|masking| *masking).ok().flatten()
}

/// Why a masked record address is refused.
pub(super) const MASKED_KEY: &str = "This record's key is masked by response masking \
     (enable_pii_masking), so the link does not name the record.";

/// Whether `address` was read from a masked page. It names no record then,
/// not even one whose key is exactly that text.
pub(super) fn is_masked_address(address: &str) -> bool {
    current().is_some_and(|masking| masking.review("", address) == MaskedInput::Refuse)
}

/// The field to render for a stored `text`: a number that will be masked is
/// shown in a text input, because a number input would show it as empty.
pub(super) fn shown_field(field: &FieldMeta, text: &str) -> Option<FieldMeta> {
    let number = matches!(field.kind, FieldKind::Number | FieldKind::Integer { .. });
    (number && current().is_some() && rullst_core::security::mask_pii(text) != text).then(|| {
        FieldMeta {
            kind: FieldKind::Text,
            ..field.clone()
        }
    })
}

/// Why submitted values could not be compared with the stored record.
pub(super) enum ReviewError {
    Record(RecordFormError),
    Input(FormInputError),
}

/// Drops from `pairs` each value that is the stored one as the masked form
/// showed it, so the update leaves that column alone, and reports whether
/// any was dropped. An edited value that still holds masked text is an error.
///
/// The record is read, within the request's tenant, only when the response is
/// masked and a value holds an asterisk. The read needs no transaction with
/// the update: it never supplies a value to write.
pub(super) async fn drop_masked_values(
    entry: &RegistryEntry,
    id: &str,
    tenant_id: Option<&str>,
    pairs: &mut Vec<(String, String)>,
) -> Result<bool, ReviewError> {
    let Some(masking) = current() else {
        return Ok(false);
    };
    if !pairs.iter().any(|(_, value)| value.contains('*')) {
        return Ok(false);
    }
    let row = load_record(entry, id, tenant_id)
        .await
        .map_err(ReviewError::Record)?;
    let submitted = pairs.len();
    for field in entry
        .fields
        .iter()
        .filter(|field| is_editable(entry, field))
    {
        let mut named = pairs
            .iter()
            .enumerate()
            .filter(|(_, (name, _))| name == field.name);
        // Validation refuses a field that was submitted twice.
        let (Some((index, (_, value))), None) = (named.next(), named.next()) else {
            continue;
        };
        match masking.review(stored_value(&row, field).text(), value) {
            MaskedInput::Store => {}
            MaskedInput::KeepStored => {
                pairs.remove(index);
            }
            MaskedInput::Refuse => {
                return Err(ReviewError::Input(FormInputError::InvalidField {
                    field: field.name,
                    reason: "still contains text masked by response masking \
                             (enable_pii_masking): enter the full value, or leave the field \
                             as it was",
                }));
            }
        }
    }
    Ok(pairs.len() < submitted)
}

/// A field whose stored value the edit form shows and whose submitted value
/// is written; validation refuses the others.
fn is_editable(entry: &RegistryEntry, field: &FieldMeta) -> bool {
    !(field.hidden
        || field.readonly
        || entry.is_key_column(field.name)
        || matches!(field.kind, FieldKind::Password))
}
