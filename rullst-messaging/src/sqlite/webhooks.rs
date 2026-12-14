//! Private composition boundaries for the outgoing webhook outbox.
use super::{
    SqliteBroker,
    storage::{MessageBinding, StorageProfile},
    transaction::{finish, storage_error},
};
use crate::{BrokerConfig, Clock, Delivery, MessagingError, MessagingKeyring, Result};
use std::sync::Arc;
use zeroize::Zeroizing;

/// The control topic holds one record; this bounds the work of one re-seal.
const MAX_RESEALED_CONTROL_ROWS: i64 = 8;

impl<C: Clock> SqliteBroker<C> {
    /// Opens the encrypted store of a webhook outbox, in one attempt:
    /// `WebhookOutbox::open` tries its whole opening again, within its own
    /// deadline. The keyring is shared, so that it can.
    pub(crate) async fn connect_webhook_store(
        database_url: String,
        config: BrokerConfig,
        keyring: Arc<MessagingKeyring>,
        clock: C,
    ) -> Result<Self> {
        let storage = StorageProfile::Encrypted(keyring);
        let options = super::file_options(&database_url, super::Waits::BROKER.lock)?;
        Self::establish(options, config, clock, storage).await
    }

    /// Re-encrypts the private control records of `topic` under the primary
    /// storage key, so the key that first sealed them can later be retired.
    /// Content, identity and fingerprint are unchanged.
    pub(crate) async fn reseal_webhook_control(&self, topic: &str) -> Result<()> {
        if self.storage.primary_key_id().is_none() {
            return Ok(());
        }
        let mut tx = self.begin_write("begin webhook control rotation").await?;
        let result = async {
            type Row = (i64, String, String, String, String, i64, Vec<u8>);
            let rows: Vec<Row> = sqlx::query_as(
                "SELECT sequence,message_id,event_kind,content_type,headers_json,published_at_ms,payload
                FROM rullst_messaging_messages WHERE namespace=? AND topic=? ORDER BY sequence LIMIT ?",
            )
            .bind(self.config.namespace().as_str())
            .bind(topic)
            .bind(MAX_RESEALED_CONTROL_ROWS)
            .fetch_all(&mut *tx)
            .await
            .map_err(|_| storage_error("read webhook control record"))?;
            for (sequence, id, kind, content_type, marker, published_at_ms, payload) in rows {
                if self.storage.is_primary_marker(&marker) {
                    continue;
                }
                let binding = MessageBinding::message(
                    self.config.namespace(),
                    topic,
                    sequence,
                    &id,
                    &kind,
                    &content_type,
                    published_at_ms,
                );
                let (headers, plaintext) = self.storage.decode_message(
                    binding,
                    marker.clone(),
                    payload,
                    self.config.max_payload_bytes(),
                )?;
                let plaintext = Zeroizing::new(plaintext);
                let (primary_marker, sealed) =
                    self.storage.encode_message(binding, &headers, &plaintext)?;
                let updated = sqlx::query(
                    "UPDATE rullst_messaging_messages SET headers_json=?,payload=?
                    WHERE namespace=? AND topic=? AND sequence=? AND headers_json=?",
                )
                .bind(primary_marker)
                .bind(sealed)
                .bind(self.config.namespace().as_str())
                .bind(topic)
                .bind(sequence)
                .bind(marker)
                .execute(&mut *tx)
                .await
                .map_err(|_| storage_error("rotate webhook control record"))?;
                if updated.rows_affected() != 1 {
                    return Err(MessagingError::CorruptStorage {
                        context: "webhook control rotation",
                    });
                }
            }
            Ok(())
        }
        .await;
        finish(tx, result, "finish webhook control rotation").await
    }
    pub(crate) async fn validate_webhook_delivery(
        &self,
        delivery: &Delivery,
        topic: &str,
        group: &str,
        window: i64,
    ) -> Result<i64> {
        let mut tx = self.begin_write("begin webhook dispatch check").await?;
        let now = self.now()?;
        let row: Option<(i64, i64)> = sqlx::query_as(
            "SELECT d.lease_expires_at_ms,m.published_at_ms
            FROM rullst_messaging_deliveries d JOIN rullst_messaging_messages m
            ON m.namespace=d.namespace AND m.topic=d.topic AND m.sequence=d.sequence
            WHERE d.namespace=? AND d.topic=? AND d.group_name=? AND d.state='in_flight'
            AND d.ack_token=? AND m.message_id=?",
        )
        .bind(self.config.namespace().as_str())
        .bind(topic)
        .bind(group)
        .bind(delivery.ack_token().as_str())
        .bind(delivery.envelope().id().as_str())
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| storage_error("check webhook lease"))?;
        let (expires, created) = row.ok_or(MessagingError::LeaseNotFound)?;
        let end = created
            .checked_add(window)
            .ok_or(MessagingError::ClockOutOfRange)?
            .min(expires);
        if now < created || now >= end {
            return Err(MessagingError::LeaseExpired);
        }
        let after = self.now()?;
        if after < now || after >= end {
            return Err(MessagingError::LeaseExpired);
        }
        tx.commit()
            .await
            .map_err(|_| storage_error("finish webhook dispatch check"))?;
        let after = self.now()?;
        if after < now || after >= end {
            return Err(MessagingError::LeaseExpired);
        }
        Ok(end)
    }
    pub(crate) async fn retry_webhook_failure(
        &self,
        id: &str,
        topic: &str,
        group: &str,
        window: i64,
    ) -> Result<()> {
        let mut tx = self.begin_write("begin webhook operator retry").await?;
        let now = self.now()?;
        let result=async {
            let row:Option<(i64,i64)>=sqlx::query_as("SELECT m.sequence,m.published_at_ms FROM rullst_messaging_messages m
                JOIN rullst_messaging_deliveries d ON d.namespace=m.namespace AND d.topic=m.topic AND d.sequence=m.sequence
                WHERE m.namespace=? AND m.topic=? AND d.group_name=? AND m.message_id=? AND d.state='dead'
                AND d.failure_code!='webhook.cancelled'")
                .bind(self.config.namespace().as_str()).bind(topic).bind(group).bind(id)
                .fetch_optional(&mut *tx).await.map_err(|_|storage_error("find webhook failure"))?;
            let (sequence,created)=row.ok_or(MessagingError::LeaseNotFound)?;
            let end=created.checked_add(window).ok_or(MessagingError::ClockOutOfRange)?;
            if now<created || now>=end {return Err(MessagingError::LeaseExpired);}
            sqlx::query("UPDATE rullst_messaging_deliveries SET state='pending',available_at_ms=?,attempt=0,
                ack_token=NULL,consumer_name=NULL,lease_expires_at_ms=NULL,failure_code=NULL,dead_lettered_at_ms=NULL
                WHERE namespace=? AND topic=? AND group_name=? AND sequence=?")
                .bind(now).bind(self.config.namespace().as_str()).bind(topic).bind(group).bind(sequence)
                .execute(&mut *tx).await.map_err(|_|storage_error("retry webhook failure"))?;
            let after=self.now()?;if after<now || after>=end {return Err(MessagingError::LeaseExpired);} Ok(())
        }.await;
        finish(tx, result, "finish webhook operator retry").await
    }
    pub(crate) async fn cancel_webhook(&self, id: &str, topic: &str, group: &str) -> Result<()> {
        let mut tx = self.begin_write("begin webhook cancellation").await?;
        let now = self.now()?;
        let result=async {
            let updated=sqlx::query("UPDATE rullst_messaging_deliveries SET state='dead',available_at_ms=NULL,
                ack_token=NULL,consumer_name=NULL,lease_expires_at_ms=NULL,failure_code='webhook.cancelled',dead_lettered_at_ms=?
                WHERE namespace=? AND topic=? AND group_name=? AND state!='acked' AND sequence IN
                (SELECT sequence FROM rullst_messaging_messages WHERE namespace=? AND topic=? AND message_id=?)")
                .bind(now).bind(self.config.namespace().as_str()).bind(topic).bind(group)
                .bind(self.config.namespace().as_str()).bind(topic).bind(id).execute(&mut *tx).await.map_err(|_|storage_error("cancel webhook"))?;
            if updated.rows_affected()!=1 {return Err(MessagingError::LeaseNotFound);} Ok(())
        }.await;
        finish(tx, result, "finish webhook cancellation").await
    }
    pub(crate) async fn purge_webhooks_before(
        &self,
        topic: &str,
        group: &str,
        cutoff: i64,
        window: i64,
        limit: i64,
    ) -> Result<u64> {
        let mut tx = self.begin_write("begin webhook retention").await?;
        let now = self.now()?;
        let result=async {
            if cutoff<0 || cutoff>now.saturating_sub(window) {return Err(MessagingError::ClockOutOfRange);}
            let deleted=sqlx::query("DELETE FROM rullst_messaging_messages WHERE namespace=? AND topic=? AND sequence IN
                (SELECT m.sequence FROM rullst_messaging_messages m JOIN rullst_messaging_deliveries d
                 ON d.namespace=m.namespace AND d.topic=m.topic AND d.sequence=m.sequence
                 WHERE m.namespace=? AND m.topic=? AND d.group_name=? AND d.state IN ('acked','dead')
                 AND m.published_at_ms < ? ORDER BY m.sequence LIMIT ?)")
                 .bind(self.config.namespace().as_str()).bind(topic).bind(self.config.namespace().as_str()).bind(topic)
                 .bind(group).bind(cutoff).bind(limit).execute(&mut *tx).await.map_err(|_|storage_error("purge webhook terminal state"))?;
            Ok(deleted.rows_affected())
        }.await;
        finish(tx, result, "finish webhook retention").await
    }

    pub(crate) async fn webhook_delivery_summary(
        &self,
        topic: &str,
        group: &str,
    ) -> Result<crate::webhooks::WebhookDeliverySummary> {
        let rows: Vec<(String, i64, i64)> = sqlx::query_as(
            "SELECT state,
                    CASE WHEN failure_code = 'webhook.cancelled' THEN 1 ELSE 0 END AS is_cancelled,
                    COUNT(*)
             FROM rullst_messaging_deliveries
             WHERE namespace = ? AND topic = ? AND group_name = ?
             GROUP BY state, is_cancelled",
        )
        .bind(self.config.namespace().as_str())
        .bind(topic)
        .bind(group)
        .fetch_all(&self.pool)
        .await
        .map_err(|_| storage_error("summarize webhook deliveries"))?;
        let (mut pending, mut in_flight, mut delivered, mut dead_lettered, mut cancelled) =
            (0_u64, 0_u64, 0_u64, 0_u64, 0_u64);
        for (state, is_cancelled, count) in rows {
            let count = u64::try_from(count).map_err(|_| MessagingError::CorruptStorage {
                context: "webhook summary count",
            })?;
            match (state.as_str(), is_cancelled != 0) {
                ("pending", _) => pending = pending.saturating_add(count),
                ("in_flight", _) => in_flight = in_flight.saturating_add(count),
                ("acked", _) => delivered = delivered.saturating_add(count),
                ("dead", true) => cancelled = cancelled.saturating_add(count),
                ("dead", false) => dead_lettered = dead_lettered.saturating_add(count),
                _ => {
                    return Err(MessagingError::CorruptStorage {
                        context: "webhook summary state",
                    });
                }
            }
        }
        Ok(crate::webhooks::WebhookDeliverySummary::new(
            pending,
            in_flight,
            delivered,
            dead_lettered,
            cancelled,
        ))
    }

    pub(crate) async fn recent_webhook_deliveries(
        &self,
        topic: &str,
        group: &str,
        limit: i64,
    ) -> Result<Vec<crate::webhooks::WebhookDeliveryRecord>> {
        type Row = (
            String,
            String,
            String,
            i64,
            i64,
            Option<String>,
            Option<i64>,
        );
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT m.message_id, m.event_kind, d.state, d.attempt, m.published_at_ms,
                    d.failure_code, d.dead_lettered_at_ms
             FROM rullst_messaging_messages m
             JOIN rullst_messaging_deliveries d
               ON d.namespace = m.namespace AND d.topic = m.topic AND d.sequence = m.sequence
             WHERE m.namespace = ? AND m.topic = ? AND d.group_name = ?
             ORDER BY m.sequence DESC
             LIMIT ?",
        )
        .bind(self.config.namespace().as_str())
        .bind(topic)
        .bind(group)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(|_| storage_error("list webhook deliveries"))?;
        let mut records = Vec::with_capacity(rows.len());
        for (id, kind, state, attempt, published_at_ms, failure_code, failed_at_ms) in rows {
            let parsed_state = parse_delivery_state(state.as_str(), failure_code.as_deref())?;
            let attempts = u32::try_from(attempt).map_err(|_| MessagingError::CorruptStorage {
                context: "webhook delivery attempts",
            })?;
            records.push(crate::webhooks::WebhookDeliveryRecord::new(
                id,
                kind,
                parsed_state,
                attempts,
                published_at_ms,
                failure_code,
                failed_at_ms,
            ));
        }
        Ok(records)
    }
}

fn parse_delivery_state(
    state: &str,
    failure_code: Option<&str>,
) -> Result<crate::webhooks::WebhookDeliveryState> {
    use crate::webhooks::WebhookDeliveryState;
    match state {
        "pending" => Ok(WebhookDeliveryState::Pending),
        "in_flight" => Ok(WebhookDeliveryState::InFlight),
        "acked" => Ok(WebhookDeliveryState::Delivered),
        "dead" if failure_code == Some("webhook.cancelled") => Ok(WebhookDeliveryState::Cancelled),
        "dead" => Ok(WebhookDeliveryState::DeadLettered),
        _ => Err(MessagingError::CorruptStorage {
            context: "webhook delivery state",
        }),
    }
}

#[cfg(test)]
#[path = "webhooks_tests.rs"]
mod tests;
