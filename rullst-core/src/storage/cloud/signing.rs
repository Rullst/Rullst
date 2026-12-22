use super::{CloudError, CloudStorageConfig, SignedDownload};
use aws_sigv4::{
    http_request::{
        PayloadChecksumKind, PercentEncodingMode, SignableBody, SignableRequest, SignatureLocation,
        SigningSettings, UriPathNormalizationMode, sign,
    },
    sign::v4,
};
use reqwest::{
    Method, Url,
    header::{HeaderMap, HeaderName, HeaderValue},
};
use std::fmt::Write;
use std::time::{Duration, SystemTime};

pub(crate) fn validate_key(key: &str) -> Result<(), CloudError> {
    if key.is_empty()
        || key.len() > 1024
        || key.chars().any(char::is_control)
        || key.contains('\\')
        || key.split('/').any(|part| matches!(part, "" | "." | ".."))
    {
        return Err(CloudError::InvalidKey);
    }
    Ok(())
}

/// Builds the path-style object URL whose path is already the SigV4
/// canonical URI: the bucket and every key segment are `UriEncode`d once.
///
/// S3 (and R2/MinIO) verify signatures against that exact form. The `url`
/// crate's path encoding leaves sub-delimiters such as `:`, `=`, `+`, `(` and
/// `)` literal, which the signer would then sign in a form S3 never computes.
pub(super) fn object_url(endpoint: &Url, bucket: &str, key: &str) -> Result<Url, CloudError> {
    validate_key(key)?;
    if endpoint.cannot_be_a_base() {
        return Err(CloudError::Configuration);
    }
    let mut path = endpoint.path().trim_end_matches('/').to_string();
    for segment in std::iter::once(bucket).chain(key.split('/')) {
        path.push('/');
        push_uri_encoded(&mut path, segment);
    }
    let mut url = endpoint.clone();
    url.set_path(&path);
    // The encoded path contains only unreserved characters, `%XX` and `/`,
    // so the URL parser must keep it byte for byte.
    if url.path() != path {
        return Err(CloudError::InvalidKey);
    }
    Ok(url)
}

/// AWS SigV4 `UriEncode` of one path segment: every byte except the
/// unreserved `A-Z a-z 0-9 - . _ ~` becomes `%XX` with uppercase hex.
fn push_uri_encoded(path: &mut String, segment: &str) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for &byte in segment.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            path.push(char::from(byte));
        } else {
            path.push('%');
            path.push(char::from(HEX[usize::from(byte >> 4)]));
            path.push(char::from(HEX[usize::from(byte & 0x0F)]));
        }
    }
}

pub(super) fn headers(
    config: &CloudStorageConfig,
    region: &str,
    method: &Method,
    url: &Url,
    body: &[u8],
    now: SystemTime,
) -> Result<HeaderMap, CloudError> {
    headers_with_extra(config, region, method, url, body, now, HeaderMap::new())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn headers_with_extra(
    config: &CloudStorageConfig,
    region: &str,
    method: &Method,
    url: &Url,
    body: &[u8],
    now: SystemTime,
    mut headers: HeaderMap,
) -> Result<HeaderMap, CloudError> {
    if *method == Method::PUT && !headers.contains_key(reqwest::header::CONTENT_TYPE) {
        headers.insert(
            reqwest::header::CONTENT_TYPE,
            HeaderValue::from_static("application/octet-stream"),
        );
    }
    sign_headers(config, region, method, url, body, now, headers)
}

/// Signs a `PUT` whose body is streamed from a file: `payload_sha256` is the
/// lowercase hexadecimal SHA-256 of the bytes that will be sent, which S3
/// checks against the body it receives.
#[cfg(all(not(target_arch = "wasm32"), feature = "orm"))]
pub(super) fn headers_for_streamed_put(
    config: &CloudStorageConfig,
    region: &str,
    url: &Url,
    payload_sha256: String,
    now: SystemTime,
) -> Result<HeaderMap, CloudError> {
    let mut headers = HeaderMap::new();
    headers.insert(
        reqwest::header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    sign_with_payload(
        config,
        region,
        &Method::PUT,
        url,
        payload_sha256,
        now,
        headers,
    )
}

/// Signs `headers` (plus `host`, `x-amz-date` and `x-amz-content-sha256`)
/// exactly as given; the URL path must already be the canonical URI.
#[allow(clippy::too_many_arguments)]
fn sign_headers(
    config: &CloudStorageConfig,
    region: &str,
    method: &Method,
    url: &Url,
    body: &[u8],
    now: SystemTime,
    headers: HeaderMap,
) -> Result<HeaderMap, CloudError> {
    // Never give upload bytes to the signer's optional raw-body trace formatter.
    let digest = <sha2::Sha256 as sha2::Digest>::digest(body);
    let mut checksum = String::with_capacity(64);
    for byte in digest.iter() {
        write!(checksum, "{byte:02x}").map_err(|_| CloudError::Signing)?;
    }
    sign_with_payload(config, region, method, url, checksum, now, headers)
}

/// [`sign_headers`] for a body whose SHA-256 (lowercase hexadecimal) is known.
#[allow(clippy::too_many_arguments)]
fn sign_with_payload(
    config: &CloudStorageConfig,
    region: &str,
    method: &Method,
    url: &Url,
    payload_sha256: String,
    now: SystemTime,
    mut headers: HeaderMap,
) -> Result<HeaderMap, CloudError> {
    check_expiry(config, now)?;
    let identity = config.credentials.credentials.clone().into();
    let mut settings = settings();
    settings.payload_checksum_kind = PayloadChecksumKind::XAmzSha256;
    let params = v4::SigningParams::builder()
        .identity(&identity)
        .region(region)
        .name("s3")
        .time(now)
        .settings(settings)
        .build()
        .map_err(|_| CloudError::Signing)?
        .into();
    let signable_headers: Vec<_> = headers
        .iter()
        .map(|(name, value)| {
            Ok((
                name.as_str(),
                value.to_str().map_err(|_| CloudError::Signing)?,
            ))
        })
        .collect::<Result<_, CloudError>>()?;
    let request = SignableRequest::new(
        method.as_str(),
        url.as_str(),
        signable_headers.iter().copied(),
        SignableBody::Precomputed(payload_sha256),
    )
    .map_err(|_| CloudError::Signing)?;
    // Upstream trace instrumentation includes the request URI; object keys are private.
    let instructions =
        tracing::dispatcher::with_default(&tracing::Dispatch::none(), || sign(request, &params))
            .map_err(|_| CloudError::Signing)?
            .into_parts()
            .0;
    for (key, value) in instructions.headers() {
        let name = HeaderName::from_bytes(key.as_bytes()).map_err(|_| CloudError::Signing)?;
        let mut value = HeaderValue::from_str(value).map_err(|_| CloudError::Signing)?;
        value.set_sensitive(true);
        headers.insert(name, value);
    }
    Ok(headers)
}

pub(super) fn signed_download(
    config: &CloudStorageConfig,
    region: &str,
    mut url: Url,
    lifetime: Duration,
    now: SystemTime,
) -> Result<SignedDownload, CloudError> {
    if lifetime < Duration::from_secs(1)
        || lifetime > Duration::from_secs(900)
        || lifetime.subsec_nanos() != 0
    {
        return Err(CloudError::InvalidLifetime);
    }
    let expires_at = now
        .checked_add(lifetime)
        .ok_or(CloudError::InvalidLifetime)?;
    check_expiry(config, expires_at)?;
    let identity = config.credentials.credentials.clone().into();
    let mut settings = settings();
    settings.signature_location = SignatureLocation::QueryParams;
    settings.expires_in = Some(lifetime);
    let params = v4::SigningParams::builder()
        .identity(&identity)
        .region(region)
        .name("s3")
        .time(now)
        .settings(settings)
        .build()
        .map_err(|_| CloudError::Signing)?
        .into();
    let request = SignableRequest::new(
        "GET",
        url.as_str(),
        std::iter::empty(),
        SignableBody::UnsignedPayload,
    )
    .map_err(|_| CloudError::Signing)?;
    let instructions =
        tracing::dispatcher::with_default(&tracing::Dispatch::none(), || sign(request, &params))
            .map_err(|_| CloudError::Signing)?
            .into_parts()
            .0;
    if instructions.headers().next().is_some() {
        return Err(CloudError::Signing);
    }
    url.query_pairs_mut().extend_pairs(
        instructions
            .params()
            .iter()
            .map(|(key, value)| (*key, value.as_ref())),
    );
    Ok(SignedDownload {
        url: url.into(),
        expires_at,
    })
}

fn settings() -> SigningSettings {
    let mut settings = SigningSettings::default();
    settings.percent_encoding_mode = PercentEncodingMode::Single;
    settings.uri_path_normalization_mode = UriPathNormalizationMode::Disabled;
    settings
}

fn check_expiry(config: &CloudStorageConfig, at: SystemTime) -> Result<(), CloudError> {
    if config
        .credentials
        .credentials
        .expiry()
        .is_some_and(|expiry| expiry <= at)
    {
        return Err(CloudError::CredentialsExpired);
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
#[path = "signing_tests.rs"]
mod tests;
