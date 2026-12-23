#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use super::*;
use crate::MailFailureClass;
use async_trait::async_trait;
use rullst_core::queue::{QueueDriver, QueueError, QueuedJob};

pub(super) struct EnvironmentGuard {
    original: BTreeMap<&'static str, Option<String>>,
}

impl EnvironmentGuard {
    pub(super) fn new() -> Self {
        Self {
            original: BTreeMap::new(),
        }
    }

    fn remember(&mut self, key: &'static str) {
        self.original
            .entry(key)
            .or_insert_with(|| std::env::var(key).ok());
    }

    pub(super) fn set(&mut self, key: &'static str, value: &str) {
        self.remember(key);
        unsafe { std::env::set_var(key, value) };
    }

    pub(super) fn clear(&mut self, key: &'static str) {
        self.remember(key);
        unsafe { std::env::remove_var(key) };
    }
}

impl Drop for EnvironmentGuard {
    fn drop(&mut self) {
        for (key, value) in &self.original {
            unsafe {
                match value {
                    Some(value) => std::env::set_var(key, value),
                    None => std::env::remove_var(key),
                }
            }
        }
    }
}

/// Clears every provider setting and the environment name, so the
/// development fallbacks apply unless a test selects another environment.
pub(super) fn clear_provider_environment(environment: &mut EnvironmentGuard) {
    for key in [
        "RULLST_ENV",
        "APP_ENV",
        "MAIL_HOST",
        "MAIL_PORT",
        "MAIL_USERNAME",
        "MAIL_PASSWORD",
        "MAIL_SMTP_REUSE_CONNECTIONS",
        "MAIL_SMTP_MAX_CONNECTIONS",
        "MAIL_SMTP_IDLE_SECONDS",
        "MAIL_SMTP_MESSAGES_PER_CONNECTION",
        "RESEND_API_KEY",
        "SENDPULSE_API_KEY",
        "AWS_REGION",
        "AWS_SES_ENDPOINT",
        "AWS_ACCESS_KEY_ID",
        "AWS_SECRET_ACCESS_KEY",
        "AWS_SESSION_TOKEN",
        "AWS_SES_TOKEN",
        "AWS_SES_BEARER_TOKEN",
    ] {
        environment.clear(key);
    }
}

#[tokio::test]
async fn resolves_every_offline_provider_and_rejects_unknown_drivers() {
    let _lock = MAIL_ENV_LOCK.lock().await;
    let mut environment = EnvironmentGuard::new();
    clear_provider_environment(&mut environment);
    let message = Message::new()
        .to("offline@example.com")
        .from("team@rullst.dev")
        .subject("resolved provider")
        .text("offline fixture");

    for name in ["log", "memory", "resend", "ses", "aws_ses", "sendpulse"] {
        environment.set("MAIL_DRIVER", name);
        let driver = Mail::resolve_driver().await.unwrap();
        driver.send(&message).await.unwrap();
    }

    environment.set("MAIL_DRIVER", "smtp");
    environment.set("MAIL_HOST", "mock_smtp");
    environment.set("MAIL_PORT", "2525");
    let smtp = Mail::resolve_driver().await.unwrap();
    #[cfg(feature = "mail-smtp")]
    smtp.send(&message).await.unwrap();
    #[cfg(not(feature = "mail-smtp"))]
    assert!(smtp.send(&message).await.is_err());

    // A real host without credentials is a real relay: an unreachable one
    // fails instead of reporting an offline success.
    let refused = crate::test_support::RefusedPort::new();
    let closed_port = refused.port.to_string();
    environment.set("MAIL_HOST", "127.0.0.1");
    environment.set("MAIL_PORT", &closed_port);
    let smtp = Mail::resolve_driver().await.unwrap();
    assert!(smtp.send(&message).await.is_err());
    #[cfg(feature = "mail-smtp")]
    {
        environment.set("MAIL_USERNAME", "relay-user");
        assert!(matches!(
            Mail::resolve_driver().await,
            Err(MailError::ConfigError(_))
        ));
        environment.clear("MAIL_USERNAME");
    }

    environment.set("MAIL_DRIVER", "unknown-provider");
    assert!(matches!(
        Mail::resolve_driver().await,
        Err(MailError::ConfigError(message)) if message.contains("unknown-provider")
    ));
}

#[tokio::test]
async fn provider_resolution_fails_closed_for_partial_or_unsafe_ses_configuration() {
    let _lock = MAIL_ENV_LOCK.lock().await;
    let mut environment = EnvironmentGuard::new();
    clear_provider_environment(&mut environment);
    environment.set("MAIL_DRIVER", "ses");

    environment.set("AWS_ACCESS_KEY_ID", "configured-access-key");
    assert!(matches!(
        Mail::resolve_driver().await,
        Err(MailError::ConfigError(message)) if message.contains("requires both")
    ));

    environment.clear("AWS_ACCESS_KEY_ID");
    environment.set("AWS_SECRET_ACCESS_KEY", "configured-secret-key");
    assert!(matches!(
        Mail::resolve_driver().await,
        Err(MailError::ConfigError(message)) if message.contains("requires both")
    ));

    environment.clear("AWS_SECRET_ACCESS_KEY");
    environment.set("AWS_SES_ENDPOINT", "http://mail.example.com/send");
    assert!(Mail::resolve_driver().await.is_err());
}

/// A driver that v13 removed fails resolution with an error that names it and
/// the migration row, whatever its credentials say, and never falls back to
/// a development driver that would report success without delivering.
#[tokio::test]
async fn removed_drivers_fail_resolution_without_falling_back() {
    let _lock = MAIL_ENV_LOCK.lock().await;
    let mut environment = EnvironmentGuard::new();
    clear_provider_environment(&mut environment);
    Mail::reset_driver();
    environment.set("SENDGRID_API_KEY", "mock_sendgrid");
    environment.set("RESEND_API_KEY", "mock_resend");
    let message = Message::new()
        .to("member@example.com")
        .from("team@rullst.dev")
        .subject("removed provider fixture")
        .text("must not be delivered");

    for (value, provider) in [
        ("sendgrid", "SendGrid"),
        ("postmark", "Postmark"),
        ("mailjet", "Mailjet"),
        ("mailjet-sandbox", "Mailjet"),
        ("mailtrap", "Mailtrap"),
        ("mailtrap-sandbox", "Mailtrap"),
        ("azure-acs", "Azure Communication Services"),
        ("SendGrid", "SendGrid"),
    ] {
        environment.set("MAIL_DRIVER", value);
        for outcome in [
            Mail::resolve_driver().await.map(|_| ()),
            Mail::send_now(message.clone()).await,
            Mail::send_now_for_tenant("tenant_acme", message.clone()).await,
        ] {
            let error = outcome.unwrap_err();
            assert_eq!(error.failure_class(), MailFailureClass::Permanent);
            assert!(
                matches!(&error, MailError::ConfigError(text)
                    if text.contains(&format!("`{}` ({provider}) was removed", value.to_ascii_lowercase()))
                        && text.contains("Mail providers removed")
                        && text.contains("migration-v13.html")),
                "{error}"
            );
        }
    }
    // Other tests share the process-wide stores, so look for this message.
    let delivered = |subject: &str| subject == "removed provider fixture";
    assert!(
        !MailTrap::sent_messages()
            .iter()
            .any(|m| delivered(&m.subject))
    );
    assert!(
        !OfflineMailMock::deliveries()
            .unwrap()
            .iter()
            .any(|d| delivered(&d.message.subject))
    );

    // The `[mail] driver` key of `Rullst.toml` resolves the same way.
    environment.clear("MAIL_DRIVER");
    let mut settings = MailSettings::default();
    settings.fill_from_rullst_toml("[mail]\ndriver = \"postmark\"\n");
    assert!(matches!(
        Mail::resolve_driver_from(&settings),
        Err(MailError::ConfigError(text)) if text.contains("`postmark` (Postmark) was removed")
    ));
}

#[tokio::test]
async fn optional_provider_settings_are_consumed_without_live_requests() {
    let _lock = MAIL_ENV_LOCK.lock().await;
    let mut environment = EnvironmentGuard::new();
    clear_provider_environment(&mut environment);

    environment.set("MAIL_DRIVER", "ses");
    environment.set("AWS_REGION", "sa-east-1");
    environment.set("AWS_SES_TOKEN", "mock_ses");
    environment.set(
        "AWS_SES_ENDPOINT",
        "http://127.0.0.1:4566/v2/email/outbound-emails",
    );
    let driver = Mail::resolve_driver().await.unwrap();
    let message = Message::new()
        .to("offline@example.com")
        .from("team@rullst.dev")
        .subject("endpoint fixture")
        .text("endpoint body");
    driver.send(&message).await.unwrap();
}

#[test]
fn schedule_conversion_rejects_pre_epoch_values() {
    let epoch = jiff::Timestamp::new(0, 123).unwrap();
    assert_eq!(
        datetime_to_system_time(&epoch).unwrap(),
        UNIX_EPOCH + Duration::from_nanos(123)
    );

    // Half a second before the epoch is second -1, not second 0.
    for before_epoch in [
        jiff::Timestamp::new(-1, 0).unwrap(),
        jiff::Timestamp::new(0, -500_000_000).unwrap(),
    ] {
        assert!(matches!(
            datetime_to_system_time(&before_epoch),
            Err(MailError::ValidationError(message)) if message.contains("predates")
        ));
    }
}

#[derive(Default)]
struct CapturedQueue {
    jobs: Arc<Mutex<Vec<CapturedJob>>>,
    failure: Option<QueueError>,
}

type CapturedJob = (String, String, Option<SystemTime>);

#[async_trait]
impl QueueDriver for CapturedQueue {
    async fn push(&self, _id: &str, job_name: &str, payload: &str) -> Result<(), QueueError> {
        if let Some(error) = &self.failure {
            return Err(QueueError::Driver(error.to_string()));
        }
        self.jobs
            .lock()
            .unwrap()
            .push((job_name.to_string(), payload.to_string(), None));
        Ok(())
    }

    async fn push_at(
        &self,
        _id: &str,
        job_name: &str,
        payload: &str,
        available_at: SystemTime,
    ) -> Result<(), QueueError> {
        if let Some(error) = &self.failure {
            return Err(QueueError::Driver(error.to_string()));
        }
        self.jobs.lock().unwrap().push((
            job_name.to_string(),
            payload.to_string(),
            Some(available_at),
        ));
        Ok(())
    }

    async fn pop(&self) -> Result<Option<QueuedJob>, QueueError> {
        Ok(None)
    }

    async fn mark_complete(&self, _job_id: &str) -> Result<(), QueueError> {
        Ok(())
    }

    async fn mark_failed(&self, _job_id: &str, _error: &str) -> Result<(), QueueError> {
        Ok(())
    }

    async fn pending_count(&self) -> Result<u64, QueueError> {
        Ok(self.jobs.lock().unwrap().len() as u64)
    }
}

fn valid_message() -> Message {
    Message::new()
        .to("recipient@example.com")
        .from("sender@example.com")
        .subject("facade contract")
        .text("bounded body")
}

#[tokio::test]
async fn explicit_queue_preserves_tenant_and_schedule_and_maps_driver_errors() {
    // `Mail::enqueue` reads `MAIL_FROM`, which other tests change.
    let _lock = MAIL_ENV_LOCK.lock().await;
    let jobs = Arc::new(Mutex::new(Vec::new()));
    let queue = Queue::custom(Box::new(CapturedQueue {
        jobs: jobs.clone(),
        failure: None,
    }));
    Mail::enqueue(&queue, valid_message()).await.unwrap();

    let scheduled_at = jiff::Timestamp::now() + jiff::SignedDuration::from_secs(30);
    Mail::enqueue_for_tenant(&queue, "tenant_acme", valid_message().send_at(scheduled_at))
        .await
        .unwrap();

    {
        let captured = jobs.lock().unwrap();
        assert_eq!(captured.len(), 2);
        assert_eq!(captured[0].0, "rullst_mail_send");
        assert!(captured[0].2.is_none());
        let unscoped: QueuedMail = serde_json::from_str(&captured[0].1).unwrap();
        assert_eq!(unscoped.schema_version, MAIL_JOB_SCHEMA_VERSION);
        assert!(unscoped.tenant_id.is_none());

        assert!(captured[1].2.is_some());
        let scoped: QueuedMail = serde_json::from_str(&captured[1].1).unwrap();
        assert_eq!(scoped.tenant_id.as_deref(), Some("tenant_acme"));
    }

    let failing = Queue::custom(Box::new(CapturedQueue {
        jobs: Arc::new(Mutex::new(Vec::new())),
        failure: Some(QueueError::Driver("offline failure".to_string())),
    }));
    assert!(matches!(
        Mail::enqueue(&failing, valid_message()).await,
        Err(MailError::TransportError { provider: "queue", message }) if message.contains("offline failure")
    ));
}

#[tokio::test]
async fn synchronous_tenant_facade_uses_custom_and_resolved_offline_drivers() {
    let _lock = MAIL_ENV_LOCK.lock().await;
    let (driver, store) = MemoryDriver::isolated();
    Mail::set_driver(Box::new(driver));
    Mail::send_now_for_tenant("tenant_acme", valid_message())
        .await
        .unwrap();
    assert_eq!(store.lock().unwrap().len(), 1);
    Mail::reset_driver();

    let mut environment = EnvironmentGuard::new();
    clear_provider_environment(&mut environment);
    environment.set("MAIL_DRIVER", "memory");
    Mail::send_now_for_tenant("tenant_globex", valid_message())
        .await
        .unwrap();

    assert!(
        Mail::send_now_for_tenant("../invalid", valid_message())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn unconfigured_driver_logs_only_outside_staging_and_production() {
    let _lock = MAIL_ENV_LOCK.lock().await;
    let mut environment = EnvironmentGuard::new();
    clear_provider_environment(&mut environment);
    environment.clear("MAIL_DRIVER");
    environment.clear("APP_ENV");
    for production in ["production", "staging"] {
        environment.set("RULLST_ENV", production);
        assert!(matches!(
            Mail::resolve_driver().await,
            Err(MailError::ConfigError(_))
        ));
    }
    environment.set("RULLST_ENV", "not-an-environment");
    assert!(matches!(
        Mail::resolve_driver().await,
        Err(MailError::ConfigError(_))
    ));
    for local in ["development", "test"] {
        environment.set("RULLST_ENV", local);
        assert!(Mail::resolve_driver().await.is_ok());
    }
    environment.clear("RULLST_ENV");
    assert!(Mail::resolve_driver().await.is_ok());
    assert!(matches!(
        default_driver_name(rullst_core::config::Environment::Production),
        Err(MailError::ConfigError(_))
    ));

    // An explicit `log` selection is honoured everywhere.
    environment.set("RULLST_ENV", "production");
    environment.set("MAIL_DRIVER", "log");
    assert!(Mail::resolve_driver().await.is_ok());
}

#[tokio::test]
async fn facade_messages_without_from_use_the_configured_default_sender() {
    let _lock = MAIL_ENV_LOCK.lock().await;
    let mut environment = EnvironmentGuard::new();
    clear_provider_environment(&mut environment);
    environment.clear("MAIL_DRIVER");
    environment.set("MAIL_FROM", "Acme Billing <billing@acme.example>");
    let anonymous = Message::new()
        .to("member@example.com")
        .subject("Default sender")
        .text("body");

    let (driver, store) = MemoryDriver::isolated();
    Mail::set_driver(Box::new(driver));
    Mail::send_now(anonymous.clone()).await.unwrap();
    Mail::send_now_for_tenant("tenant_acme", anonymous.clone())
        .await
        .unwrap();
    Mail::send_now(anonymous.clone().from("team@acme.example"))
        .await
        .unwrap();
    assert_eq!(
        Mail::default_sender().await.unwrap().as_deref(),
        Some("Acme Billing <billing@acme.example>")
    );
    environment.set("MAIL_FROM", "Acme <billing@acme.example");
    for outcome in [
        Mail::send_now(anonymous.clone().from("team@acme.example")).await,
        Mail::default_sender().await.map(|_| ()),
    ] {
        assert!(matches!(outcome, Err(MailError::ConfigError(text)) if text.contains("MAIL_FROM")));
    }
    Mail::reset_driver();
    let senders: Vec<Option<String>> = store
        .lock()
        .unwrap()
        .iter()
        .map(|message| message.from.clone())
        .collect();
    assert_eq!(
        senders,
        [
            Some("Acme Billing <billing@acme.example>".to_string()),
            Some("Acme Billing <billing@acme.example>".to_string()),
            Some("team@acme.example".to_string()),
        ]
    );

    // Queued jobs carry the default, so workers need not share the setting.
    environment.set("MAIL_FROM", "ops@acme.example");
    let jobs = Arc::new(Mutex::new(Vec::new()));
    let queue = Queue::custom(Box::new(CapturedQueue {
        jobs: jobs.clone(),
        failure: None,
    }));
    Mail::enqueue(&queue, anonymous.clone()).await.unwrap();
    let queued: QueuedMail = serde_json::from_str(&jobs.lock().unwrap()[0].1).unwrap();
    assert_eq!(queued.message.from.as_deref(), Some("ops@acme.example"));

    // Without any sender a real transport fails before network and says how
    // to configure one.
    environment.clear("MAIL_FROM");
    environment.set("MAIL_DRIVER", "resend");
    environment.set("RESEND_API_KEY", "re_live_fixture");
    assert_eq!(Mail::default_sender().await.unwrap(), None);
    let error = Mail::send_now(anonymous).await.unwrap_err();
    assert!(
        matches!(&error, MailError::ConfigError(text) if text.contains("MAIL_FROM")),
        "{error}"
    );
}
