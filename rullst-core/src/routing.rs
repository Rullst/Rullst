/// The Axum router that [`Router::nest_axum`], [`Router::merge_axum`] and
/// [`Router::into_axum`] take or return, for routes built directly on Axum
/// (for example ones that use `State<S>`, then `with_state`).
///
/// Added in 13.1.0.
pub use axum::Router as AxumRouter;

/// A wrapper around Axum's Router to provide clean integration with Rullst features
///
/// # Sharing application state
///
/// `Router` wraps an `axum::Router<()>`, whose handlers cannot take
/// `State<S>`, so it has no `with_state`. Share state in one of two ways:
///
/// - add it as a request extension with `.layer(Extension(state))` and read it
///   with the `Extension<T>` extractor, the way Rullst's own middleware passes
///   the CSRF token, the CSP nonce and the signed-in user id. Like every
///   layer, it covers only the routes added before it;
/// - build the routes that use `State<S>` as an `axum::Router<S>`, call its
///   `with_state`, and mount the result with [`Router::merge_axum`] or
///   [`Router::nest_axum`].
///
/// ```rust
/// use rullst_core::Router;
/// use rullst_core::routing::get;
/// use rullst_core::web::axum::{self, Extension, extract::State};
/// use std::sync::Arc;
///
/// #[derive(Clone)]
/// struct AppState {
///     site_name: Arc<str>,
/// }
///
/// async fn home(Extension(state): Extension<AppState>) -> String {
///     format!("Welcome to {}", state.site_name)
/// }
///
/// async fn about(State(state): State<AppState>) -> String {
///     format!("About {}", state.site_name)
/// }
///
/// let state = AppState { site_name: Arc::from("Rullst") };
/// let stateful = axum::Router::new()
///     .route("/about", get(about))
///     .with_state(state.clone());
/// let app = Router::new()
///     .route("/", get(home))
///     .layer(Extension(state))
///     .merge_axum(stateful);
/// # let _ = app;
/// ```
#[non_exhaustive]
pub struct Router {
    inner: AxumRouter,
}

impl Default for Router {
    fn default() -> Self {
        Self::new()
    }
}

impl Router {
    /// Creates a new empty `Router` with no routes configured.
    pub fn new() -> Self {
        Router {
            inner: AxumRouter::new(),
        }
    }

    /// Registers an HTTP route at the given `path` with the given method router.
    /// `method_router` is typically the result of `get(handler)`, `post(handler)`, etc.
    pub fn route<T>(self, path: &str, method_router: T) -> Self
    where
        T: Into<axum::routing::MethodRouter>,
    {
        Router {
            inner: self.inner.route(path, method_router.into()),
        }
    }

    /// Registers a WebSocket upgrade route at the given `path`.
    /// Internally maps to `GET path` since WebSocket upgrades happen over HTTP GET.
    #[cfg_attr(mutants, mutants::skip)]
    pub fn ws<H, T>(self, path: &str, handler: H) -> Self
    where
        T: 'static,
        H: axum::handler::Handler<T, ()>,
    {
        Router {
            inner: self.inner.route(path, axum::routing::get(handler)),
        }
    }

    /// Unwraps the inner [`axum::Router`]. Use this to hand the router off to `axum::serve`
    /// or to interoperate with Tower middleware that requires a raw Axum router.
    pub fn into_axum(self) -> AxumRouter {
        self.inner
    }

    /// Returns a reference to the inner [`axum::Router`].
    pub fn as_axum(&self) -> &AxumRouter {
        &self.inner
    }

    /// Returns a mutable reference to the inner [`axum::Router`].
    pub fn as_axum_mut(&mut self) -> &mut AxumRouter {
        &mut self.inner
    }

    /// Adds a fallback handler for requests that do not match any route.
    pub fn fallback<H, T>(self, handler: H) -> Self
    where
        H: axum::handler::Handler<T, ()>,
        T: 'static,
    {
        Router {
            inner: self.inner.fallback(handler),
        }
    }

    /// Adds a fallback Tower service for requests that do not match any route.
    pub fn fallback_service<S>(self, service: S) -> Self
    where
        S: tower_service::Service<
                axum::extract::Request,
                Response = axum::response::Response,
                Error = std::convert::Infallible,
            > + Clone
            + Send
            + Sync
            + 'static,
        S::Future: Send + 'static,
    {
        Router {
            inner: self.inner.fallback_service(service),
        }
    }

    /// Nests another Rullst `Router` under a path prefix.
    /// All routes defined in `router` will be reachable under `path/...`.
    pub fn nest(self, path: &str, router: Router) -> Self {
        Router {
            inner: self.inner.nest(path, router.inner),
        }
    }

    /// Nests a raw [`axum::Router`] under a path prefix.
    /// Useful for integrating third-party Axum routers (e.g. from `utoipa`, `aide`) without wrapping.
    pub fn nest_axum(self, path: &str, router: AxumRouter) -> Self {
        Router {
            inner: self.inner.nest(path, router),
        }
    }

    /// Merges a raw [`axum::Router`] into this router at the root.
    ///
    /// Equivalent to `Router::merge` on the inner `axum::Router`. This is the
    /// recommended way to compose a fully-built Axum router (for example, one
    /// produced by `utoipa_axum::OpenApiRouter::split_for_parts`) into a Rullst
    /// `Router`, since axum 0.8+ no longer allows nesting at the root path.
    pub fn merge_axum(self, router: AxumRouter) -> Self {
        Router {
            inner: self.inner.merge(router),
        }
    }

    /// Applies a Tower middleware layer to all routes in this router.
    /// The layer is cloned once per request and must be `Send + Sync + 'static`.
    #[cfg_attr(mutants, mutants::skip)]
    pub fn layer<L>(self, layer: L) -> Self
    where
        L: tower_layer::Layer<axum::routing::Route> + Clone + Send + Sync + 'static,
        L::Service: tower_service::Service<
                axum::extract::Request,
                Response = axum::response::Response,
                Error = std::convert::Infallible,
            > + Clone
            + Send
            + Sync
            + 'static,
        <L::Service as tower_service::Service<axum::extract::Request>>::Future: Send + 'static,
    {
        Router {
            inner: self.inner.layer(layer),
        }
    }
}

impl From<AxumRouter> for Router {
    fn from(inner: AxumRouter) -> Self {
        Router { inner }
    }
}

impl From<Router> for AxumRouter {
    fn from(router: Router) -> Self {
        router.inner
    }
}

impl std::ops::Deref for Router {
    type Target = AxumRouter;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl std::ops::DerefMut for Router {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

pub use axum::routing::delete;
pub use axum::routing::get;
pub use axum::routing::patch;
pub use axum::routing::post;
pub use axum::routing::put;

/// Returns an Axum `MethodRouter` that upgrades `GET` requests to a WebSocket connection.
/// Used inside `routes!` as `ws("/chat" => handler)` or directly on a `Router::ws()` call.
#[cfg_attr(mutants, mutants::skip)]
pub fn ws<H, T>(handler: H) -> axum::routing::MethodRouter
where
    T: 'static,
    H: axum::handler::Handler<T, ()>,
{
    axum::routing::get(handler)
}

#[macro_export]
/// Declarative macro for building a [`Router`] from a list of HTTP route definitions.
///
/// # Example
/// ```rust,no_run
/// use rullst_core::{routes, routing::{get, post}};
///
/// async fn home_handler() -> &'static str { "home" }
/// async fn create_user() -> &'static str { "created" }
///
/// let _router = routes![
///     get("/" => home_handler),
///     post("/users" => create_user),
/// ];
/// ```
///
/// The methods are `get`, `post`, `put`, `patch`, `delete` and `ws`. Register
/// another one with [`Router::route`] and `rullst::web::axum::routing`.
macro_rules! routes {
    (@method get $handler:expr) => { $crate::routing::get($handler) };
    (@method post $handler:expr) => { $crate::routing::post($handler) };
    (@method put $handler:expr) => { $crate::routing::put($handler) };
    (@method patch $handler:expr) => { $crate::routing::patch($handler) };
    (@method delete $handler:expr) => { $crate::routing::delete($handler) };
    (@method ws $handler:expr) => { $crate::routing::ws($handler) };
    // The path keeps the compiler's own error, which points at the method.
    (@method $method:ident $handler:expr) => {{
        ::core::compile_error!(::core::concat!(
            "`routes!` has no method `",
            ::core::stringify!($method),
            "`; use `get`, `post`, `put`, `patch`, `delete` or `ws`, or `Router::route` for another method"
        ));
        $crate::routing::$method($handler)
    }};
    ( $($method:ident ( $path:expr => $handler:expr )),* $(,)? ) => {
        {
            let mut router = $crate::Router::new();
            $(
                router = router.route($path, $crate::routes!(@method $method $handler));
            )*
            router
        }
    };
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    async fn mock_handler() -> &'static str {
        "hello"
    }

    #[tokio::test]
    async fn test_router_routes() {
        let router = Router::new()
            .route("/", get(mock_handler))
            .route("/post", post(mock_handler));

        let app = router.into_axum();

        let response = app
            .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_routes_macro() {
        let router = routes![
            get("/" => mock_handler),
            post("/submit" => mock_handler),
        ];

        let app = router.into_axum();

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/submit")
                    .method("POST")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_router_nesting() {
        let api_router = Router::new().route("/users", get(mock_handler));
        let router = Router::new().nest("/api", api_router);
        let app = router.into_axum();

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/users")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_nest_axum() {
        let axum_router = AxumRouter::new().route("/raw", axum::routing::get(mock_handler));
        let router = Router::new().nest_axum("/api", axum_router);
        let app = router.into_axum();

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/raw")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_ws_routing() {
        let router = Router::new().ws("/chat", mock_handler);
        let app = router.into_axum();

        let response = app
            .oneshot(Request::builder().uri("/chat").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_merge_axum() {
        let axum_router = AxumRouter::new().route("/merged", axum::routing::get(mock_handler));
        let router = Router::new().merge_axum(axum_router);
        let app = router.into_axum();

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/merged")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_router_from_into_conversions() {
        let raw_axum = AxumRouter::new().route("/from-axum", axum::routing::get(mock_handler));
        let mut rullst_router: Router = raw_axum.into();
        let _ = rullst_router.as_axum();
        let _ = rullst_router.as_axum_mut();

        let converted_back: AxumRouter = rullst_router.into();
        let response = converted_back
            .oneshot(
                Request::builder()
                    .uri("/from-axum")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_router_fallback_and_deref() {
        async fn custom_404() -> (StatusCode, &'static str) {
            (StatusCode::NOT_FOUND, "custom not found")
        }

        let router = Router::new()
            .route("/ok", get(mock_handler))
            .fallback(custom_404);

        let app: AxumRouter = router.into();

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/nonexistent")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
}

#[cfg(test)]
#[path = "routing_contract_tests.rs"]
mod contract_tests;
