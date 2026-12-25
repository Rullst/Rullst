//! Removing a replay claim, so that the provider's retry reaches the handler.

use super::statements::{contains_claim_sql, delete_claim_sql};
use super::{SqlWebhookReplayStore, to_i64};
use crate::CapitalError;
use crate::sql_conflict::repeat_conflicts;
use rullst_orm::sqlx;

impl SqlWebhookReplayStore {
    /// Deletes the claim of `key` recorded at `accepted_at`; a later claim of
    /// the same key, recorded after this one expired, stays.
    pub(in crate::webhook) async fn release_claim(
        &self,
        provider: &str,
        key: &str,
        accepted_at: u64,
    ) -> Result<(), CapitalError> {
        let accepted_at = to_i64(accepted_at)?;
        // One statement that commits by itself: only a deadlock can refuse it.
        // Locking the claim first, in a transaction, meets many more of them.
        let deleted = repeat_conflicts(|_| async {
            sqlx::query(delete_claim_sql(self.backend))
                .bind(provider)
                .bind(key)
                .bind(accepted_at)
                .execute(&self.pool)
                .await
                .map_err(self.during())
        })
        .await?;
        if deleted.rows_affected() == 0 {
            // The claim expired, or MariaDB stopped the DELETE (`KILL QUERY`,
            // `max_statement_time`) and answered zero rows and no error.
            let current = sqlx::query_scalar::<_, i64>(contains_claim_sql(self.backend))
                .bind(provider)
                .bind(key)
                .fetch_optional(&self.pool)
                .await
                .map_err(|_| CapitalError::WebhookReplayStoreUnavailable)?;
            if current == Some(accepted_at) {
                return Err(CapitalError::WebhookReplayStoreUnavailable);
            }
        }
        Ok(())
    }
}
