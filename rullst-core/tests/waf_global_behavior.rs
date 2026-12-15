//! A WAF composed without `Server` has no `[app] behavior` of its own: with
//! no `BehaviorVersion` request extension, `waf_middleware` and
//! `apply_security_baseline` honour the process-global configuration. This
//! binary is the only one that sets that global, and it does so before any
//! request runs.
use axum::{
    Extension, Router,
    body::Body,
    http::{Request, StatusCode},
    routing::get,
};
use rullst_core::{
    SecurityConfig,
    config::{BehaviorVersion, Environment, RullstConfig},
    security::{apply_security_baseline, waf_middleware},
};
use tower::ServiceExt;

#[tokio::test]
async fn a_standalone_waf_uses_the_global_behavior_version() {
    let mut config = RullstConfig::default();
    config.app.behavior = BehaviorVersion::V13_1;
    assert!(RullstConfig::set_global(config).is_ok());

    let routes = || Router::new().route("/page", get(|| async { "page" }));
    let middleware = routes().layer(axum::middleware::from_fn(waf_middleware));
    let baseline =
        apply_security_baseline(routes(), SecurityConfig::default(), Environment::Production)
            .unwrap();
    for (name, app) in [("waf_middleware", middleware), ("baseline", baseline)] {
        let status = |app: Router, uri: &'static str| async move {
            app.oneshot(Request::get(uri).body(Body::empty()).unwrap())
                .await
                .unwrap()
                .status()
        };
        // Refused only by the rules that `behavior = "13.1"` adds.
        let added = "/page?icon=%3Csvg%3E";
        assert_eq!(
            status(app.clone(), added).await,
            StatusCode::FORBIDDEN,
            "{name}"
        );
        assert_eq!(
            status(app.clone(), "/page?q=fine").await,
            StatusCode::OK,
            "{name}"
        );
        // A request extension, when present, decides instead of the global.
        let on_13_0 = app.layer(Extension(BehaviorVersion::V13_0));
        assert_eq!(status(on_13_0, added).await, StatusCode::OK, "{name}");
    }
}
