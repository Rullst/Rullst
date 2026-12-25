//! Startup and serving steps of [`Server`]: configuration loading, database,
//! scheduler and Traffic Shield start-up, listen-address resolution, and the
//! static or development hot-reload HTTP loop.

use super::environment::{
    development_console_enabled, insecure_listen_warning, listen_address,
    read_optional_environment_variable, resolve_environment, resolve_hot_reload_token,
};
use super::shutdown::{mark_lifecycle_ready, mark_lifecycle_stopped, shutdown_with_lifecycle};
use super::{Server, ServerError};
use crate::scheduler::{Scheduler, SchedulerHandle};
use crate::server::dylib_loader::load_dylib_router;
use crate::server::hotswap::{HotSwapService, PeerAwareHotSwap};
#[cfg(feature = "orm")]
use rullst_orm::Orm;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, RwLock};

/// Names a global configuration that the one `Server` loaded did not become.
fn report_global_conflict(outcome: crate::config::GlobalOutcome) {
    use crate::config::GlobalOutcome;
    match outcome {
        GlobalOutcome::ReplacedDefaults { differs: true } => tracing::warn!(
            "RullstConfig::global() was read before Server started and returned the defaults; \
             Server replaced them with Rullst.toml, but a reference taken earlier still holds \
             the defaults (for example a missing [app] env). Read the configuration after \
             Server starts."
        ),
        GlobalOutcome::Kept { differs: true } => tracing::warn!(
            "a global configuration was already set in this process, by \
             RullstConfig::set_global() or by an earlier Server, and it differs from this \
             Server's Rullst.toml; RullstConfig::global() keeps that one, so code that reads it \
             does not see this Server's [app] env and other settings."
        ),
        _ => {}
    }
}

/// Names each key of `Rullst.toml` that Rullst ignores, with its table.
fn report_unknown_keys(keys: &[(&'static str, String)]) {
    for (table, key) in keys {
        tracing::warn!(
            "Rullst.toml: `[{table}] {key}` is not a setting Rullst knows and is ignored; \
             check its spelling (`cargo rullst doctor` names such keys)"
        );
    }
}

impl Server {
    pub(super) async fn run_inner<F>(mut self, port: u16, shutdown: F) -> Result<(), ServerError>
    where
        F: std::future::Future<Output = ()> + Send + 'static,
    {
        // aws-lc-rs becomes the rustls process default before telemetry and
        // the database build TLS clients, unless the application chose one.
        crate::tls_provider::install_default_provider();
        // Uptime counts from process start-up, not from the first probe.
        crate::health::init_health_boot_time_if_unset();
        crate::radar::init_radar_if_unset();
        let dotenv = Self::load_dotenv_values().await?;
        #[cfg(feature = "orm")]
        crate::artisan::runner::intercept_artisan_command(None, self.db_url.as_deref()).await;
        let _ = crate::telemetry::init_telemetry();
        let app_config = Self::load_config().await?;
        let environment = resolve_environment(&app_config, &dotenv)?;
        crate::server::console::stdout_line(format_args!(
            "{}",
            crate::server::project_settings::environment_notice(
                environment,
                &dotenv,
                app_config.app.env.as_deref(),
            )
        ));
        // `RullstConfig::environment` reports the same environment.
        crate::config::record_project_environment_selector(
            dotenv
                .get("RULLST_ENV")
                .or_else(|| dotenv.get("APP_ENV"))
                .cloned(),
        );
        self.resolve_trusted_proxy(&app_config.security)?;
        self.limits = self.limits.resolve(&app_config.server)?;
        if let Some(monitor) = self.monitor.as_mut() {
            let tokens = read_optional_environment_variable(crate::monitor::MONITOR_TOKENS_ENV)?
                .or_else(|| dotenv.get(crate::monitor::MONITOR_TOKENS_ENV).cloned());
            monitor.add_environment_tokens(tokens.as_deref());
        }
        self.log_health_probes = crate::server::console::log_health_probes(
            environment,
            read_optional_environment_variable(crate::server::console::LOG_HEALTH_PROBES_VARIABLE)?,
            &dotenv,
        )?;
        self.access_log_recording = crate::server::console::access_log_recording(
            read_optional_environment_variable(crate::server::console::ACCESS_LOG_VARIABLE)?,
            &dotenv,
        )?;
        self.access_log_route_paths = self
            .access_log_paths
            .unwrap_or(app_config.app.access_log_paths)
            .writes_route(environment);

        self.init_database(&app_config, &dotenv).await?;
        self.migrate_on_startup(&dotenv).await?;
        let addr = Self::setup_networking(port, app_config.app.port, environment, &dotenv)?;
        let mut scheduler_handle = self.start_scheduler()?;
        let shield_lifecycle = self.start_traffic_shield()?;

        let server = async move {
            if let Some(lib_path) = self.hot_reload_lib.take() {
                self.run_hot_reload(
                    lib_path,
                    addr,
                    (environment, app_config.security, app_config.app.behavior),
                    shutdown,
                )
                .await
            } else {
                self.run_static(app_config, addr, environment, shutdown)
                    .await
            }
        };
        // The server owns the only scheduler handle: log task failures as
        // they happen and keep them out of the clean-shutdown result.
        let server_result = crate::server::scheduler_supervision::serve_while_draining(
            server,
            scheduler_handle.as_mut(),
        )
        .await;

        if let Some(shield) = shield_lifecycle {
            shield.shutdown();
        }
        let scheduler_result =
            crate::server::scheduler_supervision::stop_scheduler(scheduler_handle).await;

        match server_result {
            Err(error) => Err(error),
            Ok(()) => scheduler_result,
        }
    }

    #[cfg_attr(mutants, mutants::skip)]
    async fn load_dotenv_values() -> Result<HashMap<String, String>, ServerError> {
        crate::server::database_url::load_dotenv_file(std::path::Path::new(".env")).await
    }

    #[cfg_attr(mutants, mutants::skip)]
    async fn load_config() -> Result<crate::config::RullstConfig, ServerError> {
        let (app_config, unknown_keys) =
            crate::server::database_url::load_config_file_and_unknown_keys(std::path::Path::new(
                "Rullst.toml",
            ))
            .await?;
        report_unknown_keys(&unknown_keys);

        app_config
            .validate()
            .map_err(|error| ServerError::Configuration(error.to_string()))?;
        report_global_conflict(crate::config::RullstConfig::publish_global(&app_config));
        Ok(app_config)
    }

    #[cfg(feature = "orm")]
    #[cfg_attr(mutants, mutants::skip)]
    pub(super) async fn init_database(
        &mut self,
        app_config: &crate::config::RullstConfig,
        dotenv: &HashMap<String, String>,
    ) -> Result<(), ServerError> {
        if rullst_orm::Orm::try_pool().is_ok() {
            return Ok(());
        }

        if self.db_url.is_none() {
            self.db_url = crate::server::database_url::resolve_database_url(
                None,
                read_optional_environment_variable,
                dotenv,
                app_config,
            )?;
        }

        if let Some(db_url) = &self.db_url {
            crate::server::console::stdout_line(format_args!("Initializing Orm database pool..."));
            let config = crate::server::database_url::orm_config(app_config);
            Orm::init_with_config(db_url, config)
                .await
                .map_err(|error| ServerError::Database(error.to_string()))?;
            crate::server::console::stdout_line(format_args!("Database initialized successfully."));
        }

        Ok(())
    }

    #[cfg(not(feature = "orm"))]
    #[cfg_attr(mutants, mutants::skip)]
    pub(super) async fn init_database(
        &mut self,
        app_config: &crate::config::RullstConfig,
        dotenv: &HashMap<String, String>,
    ) -> Result<(), ServerError> {
        let database_requested = crate::server::database_url::resolve_database_url(
            self.db_url.as_deref(),
            read_optional_environment_variable,
            dotenv,
            app_config,
        )?
        .is_some();

        if database_requested {
            return Err(ServerError::Database(
                "rullst-core was compiled without the `orm` feature".to_string(),
            ));
        }

        Ok(())
    }

    #[cfg_attr(mutants, mutants::skip)]
    pub(super) fn start_scheduler(&mut self) -> Result<Option<SchedulerHandle>, ServerError> {
        self.scheduler
            .take()
            .map(Scheduler::start)
            .transpose()
            .map_err(ServerError::from)
    }

    #[cfg_attr(mutants, mutants::skip)]
    pub(super) fn start_traffic_shield(
        &self,
    ) -> Result<Option<crate::resilience::TrafficShield>, ServerError> {
        let Some(shield) = self.shield.clone() else {
            return Ok(None);
        };
        shield.start().map_err(ServerError::from)?;
        Ok(Some(shield))
    }

    #[cfg_attr(mutants, mutants::skip)]
    pub(super) fn setup_networking(
        fallback_port: u16,
        configured_port: Option<u16>,
        environment: crate::config::Environment,
        dotenv: &HashMap<String, String>,
    ) -> Result<SocketAddr, ServerError> {
        let host_str = read_optional_environment_variable("HOST")?
            .or(read_optional_environment_variable("RULLST_HOST")?)
            .or_else(|| dotenv.get("HOST").cloned())
            .or_else(|| dotenv.get("RULLST_HOST").cloned())
            .unwrap_or_else(|| {
                if environment.requires_secure_defaults() {
                    "0.0.0.0".to_string()
                } else {
                    "127.0.0.1".to_string()
                }
            });

        let env_port_value =
            read_optional_environment_variable("PORT")?.or_else(|| dotenv.get("PORT").cloned());
        let env_port = match env_port_value {
            Some(value) => Some(value.parse::<u16>().map_err(|_| {
                ServerError::Configuration(format!("PORT must be a valid u16, got `{value}`"))
            })?),
            None => None,
        };
        let port = env_port.or(configured_port).unwrap_or(fallback_port);

        let addr = listen_address(&host_str, port).ok_or(ServerError::InvalidAddress {
            host: host_str,
            port,
        })?;

        if development_console_enabled(cfg!(debug_assertions), environment)
            && addr.ip().is_unspecified()
        {
            crate::server::console::stderr_line(format_args!(
                "⚠️  Rullst Dev: Self-Healing Console mounted on /_rullst/*\n\
                   Set RULLST_ENV=production to disable before deploying."
            ));
        }
        // Release builds too: an unset environment is Development.
        if let Some(warning) = insecure_listen_warning(environment, addr.ip()) {
            tracing::warn!(address = %addr, %environment, "{warning}");
        }

        Ok(addr)
    }

    #[cfg_attr(mutants, mutants::skip)]
    pub(super) async fn run_hot_reload<F>(
        self,
        lib_path: String,
        addr: SocketAddr,
        (environment, security, behavior): (
            crate::config::Environment,
            crate::config::SecurityConfig,
            crate::config::BehaviorVersion,
        ),
        shutdown: F,
    ) -> Result<(), ServerError>
    where
        F: std::future::Future<Output = ()> + Send + 'static,
    {
        if !cfg!(debug_assertions) || !environment.allows_development_tools() {
            return Err(ServerError::HotReloadDisabled);
        }

        let is_dev = true;
        let reload_token = resolve_hot_reload_token()?;

        crate::server::console::stdout_line(format_args!(
            "\x1b[36mRullst: initializing the authenticated development-library reload boundary...\x1b[0m"
        ));

        let (initial_router, library) = match load_dylib_router(&lib_path, is_dev) {
            Ok(r) => r,
            Err(e) => {
                crate::server::console::stdout_line(format_args!(
                    "\x1b[31m❌ Failed to load initial dylib: {}. Make sure the dynamic library was compiled by running 'cargo build --lib'.\x1b[0m",
                    e
                ));
                return Err(ServerError::HotReload(e.to_string()));
            }
        };

        let current_router = Arc::new(RwLock::new(initial_router));
        let active_libraries = Arc::new(Mutex::new(vec![library]));
        let (hmr_sender, _receiver) = tokio::sync::broadcast::channel(32);

        let hotswap_service = HotSwapService {
            current_router: current_router.clone(),
            active_libraries: active_libraries.clone(),
            hmr_sender,
            reload_lock: Arc::new(tokio::sync::Mutex::new(())),
            reload_token,
            lib_path: lib_path.clone(),
            is_dev,
            shield: self.shield.clone(),
            limiter: self.limiter.clone(),
            lifecycle: self.lifecycle.clone(),
            trusted_proxy: self.trusted_proxy_layer(),
            machine_endpoints: self.machine_endpoints.clone(),
            access_log_route_paths: self.access_log_route_paths,
            access_log_recording: self.access_log_recording,
            security,
            behavior,
        };

        crate::server::console::stdout_line(format_args!(
            "Rullst framework serving on http://{} (authenticated development hot reload)",
            addr
        ));
        crate::server::console::stdout_line(format_args!(
            "🚀 Visit: http://localhost:{} to see the result!",
            addr.port()
        ));

        let listener = tokio::net::TcpListener::bind(addr).await?;
        mark_lifecycle_ready(self.lifecycle.as_ref())?;
        let lifecycle = self.lifecycle.clone();
        let result = axum::serve(listener, PeerAwareHotSwap(hotswap_service))
            .with_graceful_shutdown(shutdown_with_lifecycle(shutdown, lifecycle.clone()))
            .await
            .map_err(ServerError::from);
        mark_lifecycle_stopped(lifecycle.as_ref());
        flush_access_log().await;
        result
    }

    #[cfg_attr(mutants, mutants::skip)]
    async fn run_static<F>(
        self,
        app_config: crate::config::RullstConfig,
        addr: SocketAddr,
        environment: crate::config::Environment,
        shutdown: F,
    ) -> Result<(), ServerError>
    where
        F: std::future::Future<Output = ()> + Send + 'static,
    {
        let lifecycle = self.lifecycle.clone();
        let behind_trusted_proxy = self.trusted_proxy_layer().is_some();
        let limits = self.limits;
        let app = self.into_static_app_with_behavior(
            app_config.security,
            environment,
            app_config.app.behavior,
        )?;

        crate::server::console::stdout_line(format_args!(
            "{}",
            super::listen::listen_notice(addr, behind_trusted_proxy)
        ));
        crate::server::console::stdout_line(format_args!(
            "🚀 Visit: http://localhost:{} to see the result!",
            addr.port()
        ));

        let listener = tokio::net::TcpListener::bind(addr).await?;
        mark_lifecycle_ready(lifecycle.as_ref())?;
        let result = crate::server::limits::serve(
            listener,
            app,
            limits,
            shutdown_with_lifecycle(shutdown, lifecycle.clone()),
        )
        .await
        .map_err(ServerError::from);
        mark_lifecycle_stopped(lifecycle.as_ref());
        flush_access_log().await;
        result
    }
}

/// Gives the access log's writer thread up to a second to write the lines of
/// the requests served before shutdown.
#[cfg_attr(mutants, mutants::skip)]
async fn flush_access_log() {
    let _ = tokio::task::spawn_blocking(|| {
        crate::server::access_log_writer::flush(std::time::Duration::from_secs(1))
    })
    .await;
}

#[cfg(test)]
mod warning_tests {
    use super::{report_global_conflict, report_unknown_keys};
    use crate::config::GlobalOutcome;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct Captured(Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for Captured {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            if let Ok(mut buffer) = self.0.lock() {
                buffer.extend_from_slice(bytes);
            }
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Captured {
        type Writer = Captured;
        fn make_writer(&'a self) -> Self::Writer {
            self.clone()
        }
    }

    fn logged(outcome: GlobalOutcome) -> String {
        logged_by(|| report_global_conflict(outcome))
    }

    fn logged_by(report: impl FnOnce()) -> String {
        let captured = Captured::default();
        let subscriber = tracing_subscriber::fmt()
            .with_writer(captured.clone())
            .with_ansi(false)
            .finish();
        tracing::subscriber::with_default(subscriber, report);
        let bytes = captured
            .0
            .lock()
            .map(|buffer| buffer.clone())
            .unwrap_or_default();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    #[test]
    fn a_differing_early_global_is_named_and_agreement_is_silent() {
        let early = logged(GlobalOutcome::ReplacedDefaults { differs: true });
        assert!(early.contains("RullstConfig::global() was read before Server started"));
        let explicit = logged(GlobalOutcome::Kept { differs: true });
        assert!(explicit.contains("RullstConfig::set_global()"));
        for quiet in [
            GlobalOutcome::Installed,
            GlobalOutcome::ReplacedDefaults { differs: false },
            GlobalOutcome::Kept { differs: false },
        ] {
            assert_eq!(logged(quiet), "");
        }
    }
    #[test]
    fn each_unknown_key_is_named_with_its_table_and_none_is_silent() {
        let log = logged_by(|| {
            report_unknown_keys(&[
                ("database", "query_timeout_secs".to_string()),
                ("security", "csp_policy".to_string()),
            ]);
        });
        assert_eq!(log.matches(" WARN ").count(), 2, "{log}");
        assert!(log.contains("`[database] query_timeout_secs` is not a setting"));
        assert!(log.contains("`[security] csp_policy` is not a setting"));
        assert_eq!(logged_by(|| report_unknown_keys(&[])), "");
    }
}
