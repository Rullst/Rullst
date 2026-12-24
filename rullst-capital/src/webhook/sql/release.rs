//! Removing a replay claim, so that the provider's retry reaches the handler.

use super::statements::{delete_claim_sql, lock_mysql_claim_sql};
use super::{SqlWebhookBackend, SqlWebhookReplayStore, to_i64};
use crate::CapitalError;
use crate::sql_conflict::{Failure, finish, repeat_conflicts};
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
        if self.backend == SqlWebhookBackend::Mysql {
            return repeat_conflicts(|begin_statement| {
                self.release_locked_claim(begin_statement, provider, key, accepted_at)
            })
            .await;
        }
        sqlx::query(delete_claim_sql(self.backend))
            .bind(provider)
            .bind(key)
            .bind(accepted_at)
            .execute(&self.pool)
            .await
            .map_err(|_| CapitalError::WebhookReplayStoreUnavailable)?;
        Ok(())
    }

    /// [`Self::release_claim`] on MySQL and MariaDB. MariaDB can answer a
    /// DELETE that `KILL QUERY` or `max_statement_time` stopped with zero rows
    /// and no error, as if the claim were gone. So the claim is locked first:
    /// one that was there and is not deleted is an error.
    async fn release_locked_claim(
        &self,
        begin_statement: Option<&'static str>,
        provider: &str,
        key: &str,
        accepted_at: i64,
    ) -> Result<(), Failure<CapitalError>> {
        let mut transaction = self.begin_with(begin_statement).await?;
        let result = async {
            let claimed = sqlx::query_scalar::<_, i64>(lock_mysql_claim_sql())
                .bind(provider)
                .bind(key)
                .bind(accepted_at)
                .fetch_optional(&mut *transaction)
                .await
                .map_err(self.during())?;
            if claimed.is_none() {
                return Ok(());
            }
            let deleted = sqlx::query(delete_claim_sql(self.backend))
                .bind(provider)
                .bind(key)
                .bind(accepted_at)
                .execute(&mut *transaction)
                .await
                .map_err(self.during())?;
            if deleted.rows_affected() == 1 {
                Ok(())
            } else {
                Err(CapitalError::WebhookReplayStoreUnavailable.into())
            }
        }
        .await;
        finish(
            transaction,
            result,
            CapitalError::WebhookReplayStoreUnavailable,
        )
        .await
    }
}
