use tracing_core::Field;
use tracing_core::field::Visit;
use tracing_subscriber::Layer;

/// Explicit minimized OTLP export and trusted cross-process propagation.
#[cfg(feature = "telemetry")]
pub mod distributed;
pub(crate) mod orm_spans;
#[cfg(test)]
pub(crate) mod subscriber_tests;

/// A diagnostic layer that warns when known sensitive field names appear in tracing events.
///
/// This observer cannot alter an event already recorded by other layers. Callers must redact
/// values before logging them; this layer is detection, not data-loss prevention.
pub struct RedactPersonalDataLayer;

struct PrivacyVisitor {
    has_leak: bool,
    leaked_field: String,
}

impl Visit for PrivacyVisitor {
    fn record_debug(&mut self, field: &Field, _value: &dyn std::fmt::Debug) {
        let name = field.name();
        if name == "cpf" || name == "password" || name == "email" || name == "credit_card" {
            self.has_leak = true;
            self.leaked_field = name.to_string();
        }
    }
}

#[cfg_attr(mutants, mutants::skip)]
impl<S: tracing_core::Subscriber> Layer<S> for RedactPersonalDataLayer {
    fn on_event(
        &self,
        event: &tracing_core::Event<'_>,
        _ctx: tracing_subscriber::layer::Context<'_, S>,
    ) {
        let mut visitor = PrivacyVisitor {
            has_leak: false,
            leaked_field: String::new(),
        };
        event.record(&mut visitor);
        if visitor.has_leak {
            crate::server::console::stderr_line(format_args!(
                "\n🚨 [RULLST TELEMETRY AUDITOR] Sensitive field name '{}' was logged. This observer cannot redact an event already emitted; remove or redact the value at the call site.\n",
                visitor.leaked_field
            ));
        }
    }
}

/// The log filter when `RUST_LOG` is unset or does not parse: INFO, except
/// SQLx's own connection and statement events (such as `acquired
/// connection`), which only reach WARN and above. Any `RUST_LOG`, such as
/// `info,sqlx=info`, replaces it.
pub(crate) const DEFAULT_LOG_FILTER: &str = "info,sqlx=warn";

/// The filter read from `RUST_LOG`, else [`DEFAULT_LOG_FILTER`].
fn log_filter<E>(
    from_env: Result<tracing_subscriber::EnvFilter, E>,
) -> tracing_subscriber::EnvFilter {
    from_env.unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(DEFAULT_LOG_FILTER))
}

/// Spans per legacy export request unless `OTEL_BSP_MAX_EXPORT_BATCH_SIZE`
/// is set. Legacy spans keep their attributes and events, so the SDK default
/// of 512 can exceed the exporter's 1 MiB request limit.
#[cfg(feature = "telemetry")]
const LEGACY_EXPORT_BATCH: usize = 64;

#[cfg(feature = "telemetry")]
#[cfg_attr(mutants, mutants::skip)]
/// Initializes the OpenTelemetry OTLP pipeline for distributed tracing.
/// This legacy subscriber exports OTLP/HTTP protobuf to port 4318 by default.
/// Use `distributed` for an owned lifecycle and an operation/metadata allowlist.
/// Returns a Result which can be gracefully ignored if the collector is unavailable.
///
/// Spans are exported in batches of at most 64 (or
/// `OTEL_BSP_MAX_EXPORT_BATCH_SIZE`), each request body is limited to 1 MiB,
/// the `HTTP_PROXY`/`HTTPS_PROXY`/`NO_PROXY` environment variables are
/// honoured, and failed batches are reported on stderr at most once a minute.
pub fn init_telemetry() -> Result<(), Box<dyn std::error::Error>> {
    use opentelemetry_otlp::{WithExportConfig, WithHttpConfig};
    use opentelemetry_sdk::trace::{BatchConfigBuilder, BatchSpanProcessor};
    use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

    let endpoint = std::env::var("OTEL_EXPORTER_OTLP_TRACES_ENDPOINT").unwrap_or_else(|_| {
        let base = std::env::var("OTEL_EXPORTER_OTLP_ENDPOINT")
            .unwrap_or_else(|_| "http://127.0.0.1:4318".to_string());
        format!("{}/v1/traces", base.trim_end_matches('/'))
    });

    let exporter = opentelemetry_otlp::SpanExporter::builder()
        .with_http()
        .with_endpoint(&endpoint)
        .with_protocol(opentelemetry_otlp::Protocol::HttpBinary)
        .with_http_client(distributed::BoundedOtlpClient::legacy(endpoint))
        // OTLP 0.33 retries by default; keep the single-attempt export contract.
        .with_retry_policy(opentelemetry_otlp::RetryPolicy::disabled())
        .build()?;

    let resource = opentelemetry_sdk::Resource::builder()
        .with_service_name("rullst-app")
        .build();

    // The builder reads the OTEL_BSP_* variables; a valid explicit batch size
    // is kept, otherwise batches stay small enough for the request limit.
    let mut batch = BatchConfigBuilder::default();
    let explicit_batch = std::env::var("OTEL_BSP_MAX_EXPORT_BATCH_SIZE")
        .ok()
        .and_then(|size| size.parse::<usize>().ok());
    if explicit_batch.is_none() {
        batch = batch.with_max_export_batch_size(LEGACY_EXPORT_BATCH);
    }
    let processor = BatchSpanProcessor::builder(exporter)
        .with_batch_config(batch.build())
        .build();

    let provider = opentelemetry_sdk::trace::SdkTracerProvider::builder()
        .with_span_processor(processor)
        .with_resource(resource)
        .build();

    use opentelemetry::trace::TracerProvider as _;
    let tracer = provider.tracer("rullst");

    let telemetry_layer = tracing_opentelemetry::layer().with_tracer(tracer);

    let filter_layer = log_filter(tracing_subscriber::EnvFilter::try_from_default_env());
    // The OpenTelemetry layer exports every span it receives, so the ORM
    // spans are recorded from the start, as `RUST_LOG` selects them.
    crate::server::dev_telemetry::record_spans();
    let orm_spans = orm_spans::OrmSpansOnDemand::new(
        &filter_layer,
        crate::server::dev_telemetry::spans_recorded(),
    );

    tracing_subscriber::registry()
        .with(filter_layer)
        .with(orm_spans)
        .with(tracing_subscriber::fmt::layer())
        .with(RedactPersonalDataLayer)
        .with(telemetry_layer)
        .with(crate::server::dev_telemetry::query_layer())
        .try_init()?;
    // The subscriber now holds the passive ORM query layer that the
    // development dashboard and the production monitor read.
    crate::server::dev_telemetry::mark_installed();

    // Failed subscriber installation must not replace an application's provider.
    opentelemetry::global::set_tracer_provider(provider);

    Ok(())
}

#[cfg(not(feature = "telemetry"))]
#[cfg_attr(mutants, mutants::skip)]
/// Initializes local formatted tracing when the `telemetry` feature is disabled.
/// No OTLP collector or network export is enabled by this build.
pub fn init_telemetry() -> Result<(), Box<dyn std::error::Error>> {
    use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

    let filter_layer = log_filter(tracing_subscriber::EnvFilter::try_from_default_env());
    // ORM spans wait until the development endpoint or the production
    // monitor records them.
    let orm_spans = orm_spans::OrmSpansOnDemand::new(
        &filter_layer,
        crate::server::dev_telemetry::spans_recorded(),
    );

    if tracing_subscriber::registry()
        .with(filter_layer)
        .with(orm_spans)
        .with(tracing_subscriber::fmt::layer())
        .with(RedactPersonalDataLayer)
        .with(crate::server::dev_telemetry::query_layer())
        .try_init()
        .is_ok()
    {
        // The subscriber now holds the passive ORM query layer that the
        // development dashboard and the production monitor read.
        crate::server::dev_telemetry::mark_installed();
    }

    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use tracing_core::Event;
    use tracing_core::subscriber::Subscriber;
    use tracing_subscriber::Layer;
    use tracing_subscriber::layer::Context;

    #[derive(Clone)]
    struct TestLayer {
        leaks: Arc<Mutex<Vec<String>>>,
    }

    impl<S: Subscriber> Layer<S> for TestLayer {
        fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, S>) {
            let mut visitor = PrivacyVisitor {
                has_leak: false,
                leaked_field: String::new(),
            };
            event.record(&mut visitor);
            if visitor.has_leak {
                self.leaks.lock().unwrap().push(visitor.leaked_field);
            }
        }
    }

    /// Whether `filter` admits SQLx INFO, SQLx WARN, ORM INFO and application INFO.
    fn admitted(filter: tracing_subscriber::EnvFilter) -> [bool; 4] {
        use tracing_subscriber::layer::SubscriberExt;
        let subscriber = tracing_subscriber::registry().with(filter);
        tracing::subscriber::with_default(subscriber, || {
            [
                tracing::enabled!(target: "sqlx::pool::acquire", tracing::Level::INFO),
                tracing::enabled!(target: "sqlx::pool::acquire", tracing::Level::WARN),
                tracing::enabled!(target: "rullst_orm", tracing::Level::INFO),
                tracing::enabled!(target: "my_app::orders", tracing::Level::INFO),
            ]
        })
    }

    #[test]
    fn the_default_filter_quiets_sqlx_below_warn() {
        assert_eq!(DEFAULT_LOG_FILTER, "info,sqlx=warn");
        assert_eq!(admitted(log_filter(Err(()))), [false, true, true, true]);
        let rust_log = tracing_subscriber::EnvFilter::new("info,sqlx=info");
        assert_eq!(
            admitted(log_filter(Ok::<_, ()>(rust_log))),
            [true, true, true, true]
        );
    }

    #[test]
    fn test_privacy_visitor_via_event() {
        use tracing_subscriber::layer::SubscriberExt;
        let leaks = Arc::new(Mutex::new(Vec::new()));
        let layer = TestLayer {
            leaks: leaks.clone(),
        };
        let subscriber = tracing_subscriber::registry().with(layer);
        let _guard = tracing::subscriber::set_default(subscriber);

        tracing::info!(cpf = "123", "test cpf");
        tracing::info!(password = "abc", "test pwd");
        tracing::info!(email = "a@b.com", "test email");
        tracing::info!(credit_card = "4444", "test cc");
        tracing::info!(safe_field = "ok", "test safe");

        let l = leaks.lock().unwrap();
        assert_eq!(l.len(), 4);
        assert!(l.contains(&"cpf".to_string()));
        assert!(l.contains(&"password".to_string()));
        assert!(l.contains(&"email".to_string()));
        assert!(l.contains(&"credit_card".to_string()));
    }
}
