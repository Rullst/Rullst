//! Giving the units of a claim back.

use super::statements::{
    decrement_counter_sql, delete_claim_sql, select_claim_to_release_sql, take_write_lock_sql,
};
use super::{SqlQuotaStore, read_u64, to_i64};
use crate::quota::{QuotaError, QuotaGrant, QuotaRequest, tokens_match};
use crate::sql_conflict::{Failure, finish};
use rullst_orm::sqlx::{Any, Row as _, Transaction};

impl SqlQuotaStore {
    pub(super) async fn release_once(
        &self,
        begin_statement: Option<&'static str>,
        grant: &QuotaGrant,
    ) -> Result<bool, Failure<QuotaError>> {
        let mut transaction = self.begin_with(begin_statement).await?;
        let result = self.release_in(&mut transaction, grant).await;
        finish(transaction, result, QuotaError::StorageUnavailable).await
    }

    pub(super) async fn release_in(
        &self,
        transaction: &mut Transaction<'_, Any>,
        grant: &QuotaGrant,
    ) -> Result<bool, Failure<QuotaError>> {
        self.ensure_case_sensitive_keys(&mut **transaction).await?;
        let request = grant.request();
        if let Some(statement) = take_write_lock_sql(self.backend) {
            rullst_orm::sqlx::query(statement)
                .bind(request.subject.kind())
                .bind(request.subject.id())
                .bind(request.feature())
                .bind(request.event_key())
                .execute(&mut **transaction)
                .await
                .map_err(self.during())?;
        }
        let row = rullst_orm::sqlx::query(select_claim_to_release_sql(self.backend))
            .bind(request.subject.kind())
            .bind(request.subject.id())
            .bind(request.feature())
            .bind(request.event_key())
            .fetch_optional(&mut **transaction)
            .await
            .map_err(self.during())?;
        let Some(row) = row else {
            return Ok(false);
        };
        let token = row
            .try_get::<String, _>("claim_token")
            .map_err(|_| QuotaError::CorruptState)?;
        if !tokens_match(&token, &grant.claim_token) {
            return Err(QuotaError::GrantMismatch.into());
        }
        let units = read_u64(&row, "units")?;
        let deleted = self.delete_claim_in(transaction, request, &token).await?;
        if !deleted {
            // On PostgreSQL a concurrent release deleted the claim after the
            // read above, which waited on its row lock: already released.
            return if self.holds_its_rows() {
                Err(QuotaError::StorageUnavailable.into())
            } else {
                Ok(false)
            };
        }
        let decremented = rullst_orm::sqlx::query(decrement_counter_sql(self.backend))
            .bind(to_i64(units)?)
            .bind(request.subject.kind())
            .bind(request.subject.id())
            .bind(request.feature())
            .bind(to_i64(units)?)
            .execute(&mut **transaction)
            .await
            .map_err(self.during())?;
        if decremented.rows_affected() != 1 {
            // A counter below the units of its claim is corrupt.
            let used = self
                .usage_in(transaction, request.subject(), request.feature())
                .await?;
            return Err(if used < units {
                QuotaError::CorruptState.into()
            } else {
                QuotaError::StorageUnavailable.into()
            });
        }
        Ok(true)
    }

    /// Whether the claim was there and is deleted.
    pub(super) async fn delete_claim_in(
        &self,
        transaction: &mut Transaction<'_, Any>,
        request: &QuotaRequest,
        claim_token: &str,
    ) -> Result<bool, Failure<QuotaError>> {
        let deleted = rullst_orm::sqlx::query(delete_claim_sql(self.backend))
            .bind(request.subject.kind())
            .bind(request.subject.id())
            .bind(request.feature())
            .bind(request.event_key())
            .bind(claim_token)
            .execute(&mut **transaction)
            .await
            .map_err(self.during())?;
        Ok(deleted.rows_affected() == 1)
    }
}
