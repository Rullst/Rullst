// src/resolver.rs — Dynamic multi-tenant mail driver resolver.

use crate::drivers::{MailDriver, MailError};
use crate::message::Message;
use crate::pipeline::DeliveryPipeline;
use async_trait::async_trait;
use rullst_core::security::TenantContext;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

/// Dynamic Multi-Tenant Mail Resolver.
///
/// In multi-tenant B2B SaaS applications, each tenant or organization may use
/// their own SMTP credentials, custom domain sender addresses, or dedicated REST API keys
/// (e.g. Resend, AWS SES, SendPulse).
///
/// `TenantMailResolver` dynamically routes outbound emails to the driver configured
/// for the specified tenant, falling back to a global default driver if configured.
pub struct TenantMailResolver {
    drivers: RwLock<HashMap<String, Arc<dyn MailDriver>>>,
    default_driver: Option<Arc<dyn MailDriver>>,
}

impl Default for TenantMailResolver {
    fn default() -> Self {
        Self::new()
    }
}

impl TenantMailResolver {
    /// Creates a new empty `TenantMailResolver`.
    pub fn new() -> Self {
        Self {
            drivers: RwLock::new(HashMap::new()),
            default_driver: None,
        }
    }

    /// Creates a new `TenantMailResolver` with a fallback default mail driver.
    pub fn with_default(default_driver: impl MailDriver + 'static) -> Self {
        Self {
            drivers: RwLock::new(HashMap::new()),
            default_driver: Some(Arc::new(default_driver)),
        }
    }

    /// Creates a new `TenantMailResolver` with an `Arc`-wrapped default mail driver.
    pub fn with_default_arc(default_driver: Arc<dyn MailDriver>) -> Self {
        Self {
            drivers: RwLock::new(HashMap::new()),
            default_driver: Some(default_driver),
        }
    }

    /// Registers a custom `MailDriver` for a validated tenant ID.
    pub fn register(
        &self,
        tenant_id: impl Into<String>,
        driver: impl MailDriver + 'static,
    ) -> Result<(), MailError> {
        self.register_arc(tenant_id, Arc::new(driver))
    }

    /// Registers a custom driver using tenant identity established by trusted auth middleware.
    pub fn register_for_context(
        &self,
        context: &TenantContext,
        driver: impl MailDriver + 'static,
    ) -> Result<(), MailError> {
        self.register(&context.tenant_id, driver)
    }

    /// Registers an `Arc`-wrapped `MailDriver` for a validated tenant ID.
    pub fn register_arc(
        &self,
        tenant_id: impl Into<String>,
        driver: Arc<dyn MailDriver>,
    ) -> Result<(), MailError> {
        let tenant_id = tenant_id.into();
        DeliveryPipeline::validate_tenant_id(&tenant_id)?;
        let mut drivers = self.drivers.write().map_err(|_| registry_unavailable())?;
        drivers.insert(tenant_id, driver);
        Ok(())
    }

    /// Registers an `Arc`-wrapped driver for an authenticated tenant context.
    pub fn register_arc_for_context(
        &self,
        context: &TenantContext,
        driver: Arc<dyn MailDriver>,
    ) -> Result<(), MailError> {
        self.register_arc(&context.tenant_id, driver)
    }

    /// Removes a tenant's registered driver.
    pub fn remove(&self, tenant_id: &str) -> Result<Option<Arc<dyn MailDriver>>, MailError> {
        DeliveryPipeline::validate_tenant_id(tenant_id)?;
        Ok(self
            .drivers
            .write()
            .map_err(|_| registry_unavailable())?
            .remove(tenant_id))
    }

    /// Retrieves the driver registered for a tenant, if present.
    pub fn get_driver(&self, tenant_id: &str) -> Result<Option<Arc<dyn MailDriver>>, MailError> {
        DeliveryPipeline::validate_tenant_id(tenant_id)?;
        Ok(self
            .drivers
            .read()
            .map_err(|_| registry_unavailable())?
            .get(tenant_id)
            .cloned())
    }

    /// Retrieves the driver selected by an authenticated tenant context.
    pub fn get_driver_for_context(
        &self,
        context: &TenantContext,
    ) -> Result<Option<Arc<dyn MailDriver>>, MailError> {
        self.get_driver(&context.tenant_id)
    }

    /// Checks if a driver is registered for the specified tenant.
    pub fn has_tenant(&self, tenant_id: &str) -> Result<bool, MailError> {
        Ok(self.get_driver(tenant_id)?.is_some())
    }

    /// Returns the total number of registered tenant drivers.
    pub fn tenant_count(&self) -> Result<usize, MailError> {
        Ok(self
            .drivers
            .read()
            .map_err(|_| registry_unavailable())?
            .len())
    }

    /// Dispatches an email using the driver registered for the specified tenant.
    ///
    /// If no driver is explicitly registered for `tenant_id`, the message is dispatched
    /// using the `default_driver` if one was provided; otherwise, returns `MailError::ConfigError`.
    pub async fn send_for_tenant(
        &self,
        tenant_id: &str,
        message: &Message,
    ) -> Result<(), MailError> {
        let prepared = DeliveryPipeline::prepare_for_tenant(tenant_id, message)?;
        let message = prepared.message();
        // The selected driver keeps the tenant context, so tenant-aware
        // wrappers and nested resolvers do not fall back to their global path.
        self.driver_for_tenant(tenant_id)?
            .send_for_tenant(tenant_id, message)
            .await
    }

    /// The tenant's driver, or the default driver when it has none.
    fn driver_for_tenant(&self, tenant_id: &str) -> Result<Arc<dyn MailDriver>, MailError> {
        self.get_driver(tenant_id)?
            .or_else(|| self.default_driver.clone())
            .ok_or_else(|| {
                MailError::ConfigError(format!(
                    "No mail driver registered for tenant '{tenant_id}' and no default fallback driver configured"
                ))
            })
    }

    /// Dispatches with credentials selected directly from a trusted tenant context.
    ///
    /// The context is intentionally passed explicitly: the resolver does not use task-local or
    /// process-global ambient identity that could leak across concurrent requests.
    pub async fn send_for_context(
        &self,
        context: &TenantContext,
        message: &Message,
    ) -> Result<(), MailError> {
        self.send_for_tenant(&context.tenant_id, message).await
    }
}

fn registry_unavailable() -> MailError {
    MailError::ConfigError("tenant mail driver registry is unavailable".to_string())
}

#[async_trait]
impl MailDriver for TenantMailResolver {
    async fn send_with_delivery_id(
        &self,
        message: &Message,
        delivery_id: &str,
    ) -> Result<(), MailError> {
        crate::drivers::traits::validate_delivery_id(delivery_id)?;
        let prepared = DeliveryPipeline::prepare(message)?;
        match &self.default_driver {
            Some(driver) => {
                driver
                    .send_with_delivery_id(prepared.message(), delivery_id)
                    .await
            }
            None => Err(MailError::ConfigError(
                "No default mail driver configured".into(),
            )),
        }
    }

    async fn send(&self, message: &Message) -> Result<(), MailError> {
        let prepared = DeliveryPipeline::prepare(message)?;
        let message = prepared.message();
        if let Some(ref default) = self.default_driver {
            default.send(message).await
        } else {
            Err(MailError::ConfigError(
                "TenantMailResolver invoked without tenant context and no default fallback driver is configured"
                    .to_string(),
            ))
        }
    }

    async fn send_for_tenant(&self, tenant_id: &str, message: &Message) -> Result<(), MailError> {
        TenantMailResolver::send_for_tenant(self, tenant_id, message).await
    }

    async fn send_for_tenant_with_delivery_id(
        &self,
        tenant_id: &str,
        message: &Message,
        delivery_id: &str,
    ) -> Result<(), MailError> {
        crate::drivers::traits::validate_delivery_id(delivery_id)?;
        let prepared = DeliveryPipeline::prepare_for_tenant(tenant_id, message)?;
        self.driver_for_tenant(tenant_id)?
            .send_for_tenant_with_delivery_id(tenant_id, prepared.message(), delivery_id)
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drivers::MemoryDriver;

    #[tokio::test]
    async fn selected_drivers_receive_the_tenant_context() {
        use crate::{BoundedMailObserver, ObservedMailDriver};
        let observer = BoundedMailObserver::new(4).expect("observer");
        let (tenant, _) = MemoryDriver::isolated();
        let (fallback, _) = MemoryDriver::isolated();
        let resolver = TenantMailResolver::with_default(
            ObservedMailDriver::try_new("default", fallback, observer.clone()).expect("wrapper"),
        );
        resolver
            .register(
                "tenant_acme",
                ObservedMailDriver::try_new("tenant", tenant, observer.clone()).expect("wrapper"),
            )
            .expect("register");
        let message = Message::new().to("owner@acme.example").subject("Scoped");
        for tenant_id in ["tenant_acme", "tenant_other"] {
            resolver
                .send_for_tenant(tenant_id, &message)
                .await
                .expect("delivery");
        }

        let (inner_tenant, inner_store) = MemoryDriver::isolated();
        let (inner_default, inner_default_store) = MemoryDriver::isolated();
        let inner = TenantMailResolver::with_default(inner_default);
        inner
            .register("tenant_acme", inner_tenant)
            .expect("register");
        let outer = TenantMailResolver::new();
        outer
            .register("tenant_acme", inner)
            .expect("register nested");
        outer
            .send_for_tenant("tenant_acme", &message)
            .await
            .expect("nested delivery");

        let snapshot = observer.snapshot().expect("snapshot");
        let observed: Vec<(&str, bool)> = snapshot
            .observations()
            .iter()
            .map(|observation| (observation.provider(), observation.tenant_scoped()))
            .collect();
        assert_eq!(observed, [("tenant", true), ("default", true)]);
        assert_eq!(inner_store.lock().expect("inner store").len(), 1);
        assert!(
            inner_default_store
                .lock()
                .expect("inner default")
                .is_empty()
        );
    }

    #[tokio::test]
    async fn poisoned_registry_fails_closed_without_default_delivery() {
        let (default_driver, default_store) = MemoryDriver::isolated();
        let resolver = Arc::new(TenantMailResolver::with_default(default_driver));
        let poison_target = Arc::clone(&resolver);
        let poisoner = std::thread::spawn(move || {
            let _guard = poison_target
                .drivers
                .write()
                .expect("registry lock before intentional poison");
            panic!("intentional test-only registry poison");
        });
        assert!(poisoner.join().is_err());

        let result = resolver
            .send_for_tenant(
                "tenant_acme",
                &Message::new()
                    .to("owner@acme.example")
                    .subject("Fail closed"),
            )
            .await;

        assert!(matches!(result, Err(MailError::ConfigError(_))));
        assert!(default_store.lock().expect("default store").is_empty());
    }

    #[tokio::test]
    async fn arc_and_context_forms_register_select_and_fall_back() {
        let (default_driver, default_store) = MemoryDriver::isolated();
        let resolver = TenantMailResolver::with_default_arc(Arc::new(default_driver));
        let context = TenantContext::try_new("tenant_acme").expect("tenant context");
        let (tenant, tenant_store) = MemoryDriver::isolated();
        resolver
            .register_arc_for_context(&context, Arc::new(tenant))
            .expect("register");
        assert!(resolver.has_tenant("tenant_acme").expect("lookup"));
        assert!(
            resolver
                .get_driver_for_context(&context)
                .expect("lookup")
                .is_some()
        );
        let message = Message::new().to("owner@acme.example").subject("Scoped");
        for tenant_id in ["tenant_acme", "tenant_other"] {
            resolver
                .send_for_tenant(tenant_id, &message)
                .await
                .expect("delivery");
        }
        assert_eq!(tenant_store.lock().expect("tenant store").len(), 1);
        assert_eq!(default_store.lock().expect("default store").len(), 1);
    }
}
