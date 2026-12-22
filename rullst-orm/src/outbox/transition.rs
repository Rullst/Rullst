//! Claim-token-guarded outbox state transitions (acknowledge and fail).

use super::claim::retry_deadlocks;
use super::sql::*;
use super::{MAX_ERROR_LEN, ensure_outside_managed_transaction, unix_now, validate_key};
use crate::{Error, Orm};

pub(super) enum Transition<'a> {
    Delivered,
    Failed {
        error: &'a str,
        max_attempts: i32,
        retry_at_epoch: i64,
        retry_delay_seconds: i64,
    },
}

pub(super) async fn transition(
    id: i64,
    claim_key: &str,
    transition: Transition<'_>,
) -> Result<bool, Error> {
    ensure_outside_managed_transaction()?;
    if id <= 0 {
        return Err(Error::Validation("outbox id must be positive".to_string()));
    }
    validate_key("claim_key", claim_key)?;
    if let Transition::Failed {
        error,
        max_attempts,
        retry_delay_seconds,
        ..
    } = transition
        && (!(1..=100).contains(&max_attempts)
            || !(0..=86_400).contains(&retry_delay_seconds)
            || error.is_empty()
            || error.len() > MAX_ERROR_LEN
            || error.chars().any(char::is_control))
    {
        return Err(Error::Validation(
            "outbox failure policy is outside its bound".to_string(),
        ));
    }
    let driver = Orm::driver()?;
    let pool = Orm::pool()?;
    let now_epoch_seconds = unix_now()?;
    // A deadlock victim's update was rolled back; its guard (status, token
    // and lease) is checked again.
    let transition = &transition;
    let rows = retry_deadlocks(driver, || async move {
        Ok(execute(pool, driver, id, claim_key, transition, now_epoch_seconds).await)
    })
    .await?;
    Ok(rows == 1)
}

async fn execute(
    pool: &crate::RullstPool,
    driver: &str,
    id: i64,
    claim_key: &str,
    transition: &Transition<'_>,
    now_epoch_seconds: i64,
) -> Result<u64, sqlx::Error> {
    let result = match transition {
        Transition::Delivered => {
            let sql = if driver == "postgres" {
                POSTGRES_ACK
            } else {
                PORTABLE_ACK
            };
            sqlx::query(sql)
                .bind("delivered")
                .bind("")
                .bind("")
                .bind(0_i64)
                .bind(now_epoch_seconds)
                .bind(id)
                .bind("processing")
                .bind(claim_key)
                .bind(now_epoch_seconds)
                .execute(pool)
                .await?
        }
        Transition::Failed {
            error,
            max_attempts,
            retry_at_epoch,
            ..
        } => {
            let sql = if driver == "postgres" {
                POSTGRES_FAIL
            } else {
                PORTABLE_FAIL
            };
            sqlx::query(sql)
                .bind(*max_attempts)
                .bind("dead_letter")
                .bind("pending")
                .bind(*retry_at_epoch)
                .bind("")
                .bind("")
                .bind(0_i64)
                .bind(*error)
                .bind(id)
                .bind("processing")
                .bind(claim_key)
                .bind(now_epoch_seconds)
                .execute(pool)
                .await?
        }
    };
    Ok(result.rows_affected())
}
