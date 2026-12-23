// src/drivers/traits.rs — MailDriver trait definition.

use crate::error::MailError;
use crate::message::Message;
use crate::pipeline::DeliveryPipeline;
use async_trait::async_trait;

#[async_trait]
/// Interface for different email dispatching backends.
pub trait MailDriver: Send + Sync {
    /// Dispatches the given email message.
    async fn send(&self, message: &Message) -> Result<(), MailError>;

    /// Sends with a stable outbox identity. The default remains at-least-once;
    /// only providers with native idempotency (currently Resend) override it.
    /// Never assume a Message-ID or this method implies exactly-once delivery.
    async fn send_with_delivery_id(
        &self,
        message: &Message,
        delivery_id: &str,
    ) -> Result<(), MailError> {
        validate_delivery_id(delivery_id)?;
        self.send(message).await
    }

    /// Dispatches for a validated tenant context.
    ///
    /// Drivers without tenant-specific credentials safely reuse their normal transport.
    /// Resolvers override this method to select the tenant's isolated driver.
    async fn send_for_tenant(&self, tenant_id: &str, message: &Message) -> Result<(), MailError> {
        let prepared = DeliveryPipeline::prepare_for_tenant(tenant_id, message)?;
        self.send(prepared.message()).await
    }

    /// Dispatches for a validated tenant context with a stable delivery
    /// identity, as the queue worker does for a tenant's job (since 13.1).
    ///
    /// The default keeps the tenant and drops the identity, so a driver
    /// written for 13.0 still selects the tenant's transport. A wrapper or a
    /// resolver forwards both; a provider with native idempotency uses it.
    async fn send_for_tenant_with_delivery_id(
        &self,
        tenant_id: &str,
        message: &Message,
        delivery_id: &str,
    ) -> Result<(), MailError> {
        validate_delivery_id(delivery_id)?;
        self.send_for_tenant(tenant_id, message).await
    }
}

pub(crate) fn validate_delivery_id(value: &str) -> Result<(), MailError> {
    if !(16..=128).contains(&value.len())
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        return Err(MailError::ValidationError(
            "delivery ID must be a bounded opaque identifier".into(),
        ));
    }
    Ok(())
}
