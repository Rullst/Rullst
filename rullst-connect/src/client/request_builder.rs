use serde_json::Value;

use super::traits::{HttpClient, HttpRequest, HttpResponse};
use crate::error::{
    MAX_PROVIDER_ERROR_CODE_BYTES, MAX_PROVIDER_ERROR_MESSAGE_BYTES, bounded_provider_text,
    describe_body,
};

/// A fluent builder for HTTP requests, matching the subset of reqwest used by providers.
pub struct RequestBuilder<'a> {
    client: &'a dyn HttpClient,
    req: HttpRequest,
}

impl<'a> RequestBuilder<'a> {
    pub fn new(
        client: &'a dyn HttpClient,
        method: impl Into<std::borrow::Cow<'static, str>>,
        url: impl Into<String>,
    ) -> Self {
        Self {
            client,
            req: HttpRequest {
                method: method.into(),
                url: url.into(),
                headers: reqwest::header::HeaderMap::new(),
                form: None,
                json: None,
                basic_auth: None,
                bearer_auth: None,
            },
        }
    }

    pub fn header(mut self, key: &str, value: &str) -> Self {
        if let (Ok(name), Ok(val)) = (
            reqwest::header::HeaderName::try_from(key),
            reqwest::header::HeaderValue::try_from(value),
        ) {
            self.req.headers.insert(name, val);
        }
        self
    }

    pub fn bearer_auth(mut self, token: &str) -> Self {
        self.req.bearer_auth = Some(token.to_owned());
        self
    }

    pub fn basic_auth(
        mut self,
        username: impl Into<String>,
        password: Option<impl Into<String>>,
    ) -> Self {
        self.req.basic_auth = Some((username.into(), password.map(Into::into)));
        self
    }

    pub fn json(mut self, value: Value) -> Self {
        self.req.json = Some(value);
        self
    }

    pub fn form<T: serde::Serialize + ?Sized>(mut self, form: &T) -> Self {
        self.req.form = serde_urlencoded::to_string(form).ok();
        self
    }

    pub async fn send(self) -> Result<ResponseWrapper, crate::error::ConnectError> {
        let res = self.client.execute(self.req).await?;
        Ok(ResponseWrapper { res })
    }
}

#[derive(Debug)]
pub struct ResponseWrapper {
    pub(crate) res: HttpResponse,
}

impl ResponseWrapper {
    /// Returns [`crate::error::ConnectError::ProviderApiError`] for a status of 400 or above.
    ///
    /// `code` is the provider's OAuth `error` value (at most 128 bytes) or
    /// `HTTP_<status>`. `message` is the provider's own error text, at most
    /// 512 bytes: `error_description`, else a top-level `message`, else the
    /// `message` of an `error` object. Longer text is cut at the last UTF-8
    /// character boundary within the limit and ends with `... (truncated)`.
    ///
    /// Any other body can hold a token or a code, so `message` then only
    /// describes it: the names of its JSON fields, or its kind and size.
    pub fn error_for_status(self) -> Result<Self, crate::error::ConnectError> {
        if self.res.status >= 400 {
            tracing::error!("HTTP status {} received", self.res.status);
            let body = &self.res.body;
            // Provider text is untrusted and may be localized: bound it by bytes
            // without splitting a UTF-8 character, which would panic.
            let code = match body["error"].as_str() {
                Some(error) => bounded_provider_text(error, MAX_PROVIDER_ERROR_CODE_BYTES),
                None => format!("HTTP_{}", self.res.status),
            };
            let message = body["error_description"]
                .as_str()
                .or_else(|| body["message"].as_str())
                .or_else(|| body["error"]["message"].as_str())
                .map_or_else(
                    || describe_body(body),
                    |text| bounded_provider_text(text, MAX_PROVIDER_ERROR_MESSAGE_BYTES),
                );
            Err(crate::error::ConnectError::ProviderApiError { code, message })
        } else {
            Ok(self)
        }
    }

    pub(crate) fn error_for_status_redacted(
        self,
        operation: &'static str,
    ) -> Result<Self, crate::error::ConnectError> {
        if !(200..300).contains(&self.res.status) {
            Err(crate::error::ConnectError::ProviderApiError {
                code: format!("HTTP_{}", self.res.status),
                message: format!("provider rejected the {operation} request"),
            })
        } else {
            Ok(self)
        }
    }

    /// Decodes the JSON body.
    ///
    /// The error says which field is missing or which type was expected,
    /// without the value the provider sent.
    pub async fn json<T>(self) -> Result<T, crate::error::ConnectError>
    where
        T: serde::de::DeserializeOwned,
    {
        let t = serde_json::from_value(self.res.body).map_err(crate::error::unexpected_body)?;
        Ok(t)
    }
}

/// Extension trait to provide the fluent builder API (like reqwest).
pub trait HttpClientExt {
    fn get(&self, url: impl Into<String>) -> RequestBuilder<'_>;
    fn post(&self, url: impl Into<String>) -> RequestBuilder<'_>;
    fn delete(&self, url: impl Into<String>) -> RequestBuilder<'_>;
}

impl HttpClientExt for dyn HttpClient + '_ {
    fn get(&self, url: impl Into<String>) -> RequestBuilder<'_> {
        RequestBuilder::new(self, "GET", url.into())
    }
    fn post(&self, url: impl Into<String>) -> RequestBuilder<'_> {
        RequestBuilder::new(self, "POST", url.into())
    }

    fn delete(&self, url: impl Into<String>) -> RequestBuilder<'_> {
        RequestBuilder::new(self, "DELETE", url.into())
    }
}
