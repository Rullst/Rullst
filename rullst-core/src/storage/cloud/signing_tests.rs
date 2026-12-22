//! SigV4 canonical-path fixtures for S3 object keys.
//!
//! The two `aws_*` tests reproduce the published AWS S3 SigV4 examples. The
//! path-style signatures were computed independently from the AWS
//! specification (canonical URI = `UriEncode` of the decoded bucket and key)
//! with a reference implementation that reproduces both AWS examples.

use super::*;
use crate::security::TenantMembership;
use crate::storage::cloud::CloudCredentials;
use crate::{Storage, TenantStorage};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const EXAMPLE_ACCESS_KEY: &str = "AKIAIOSFODNN7EXAMPLE";
const EXAMPLE_SECRET_KEY: &str = "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY";

/// A key containing every character class that S3 canonicalizes differently
/// from the `url` crate's path-segment set, plus Unicode and `%`.
const SPECIAL_KEY: &str = "tenants/acme:prod/Report (final)+v=1,a;b@c!*'$&^|á%.pdf";
const SPECIAL_PATH: &str = "/private-files/tenants/acme%3Aprod/Report%20%28final%29%2Bv%3D1%2Ca%3Bb%40c%21%2A%27%24%26%5E%7C%C3%A1%25.pdf";

fn example_config() -> CloudStorageConfig {
    CloudStorageConfig::new(CloudCredentials::new(EXAMPLE_ACCESS_KEY, EXAMPLE_SECRET_KEY).unwrap())
}

/// `20130524T000000Z`, the timestamp used by the AWS examples.
fn example_time() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_369_353_600)
}

fn endpoint() -> Url {
    Url::parse("https://s3.us-east-1.amazonaws.com/").unwrap()
}

fn authorization(headers: &HeaderMap) -> String {
    headers
        .get(reqwest::header::AUTHORIZATION)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string()
}

#[test]
fn aws_get_object_example_signature_is_reproduced() {
    let url = Url::parse("https://examplebucket.s3.amazonaws.com/test.txt").unwrap();
    let mut extra = HeaderMap::new();
    extra.insert(
        reqwest::header::RANGE,
        HeaderValue::from_static("bytes=0-9"),
    );
    let headers = sign_headers(
        &example_config(),
        "us-east-1",
        &Method::GET,
        &url,
        &[],
        example_time(),
        extra,
    )
    .unwrap();
    let authorization = authorization(&headers);
    assert!(
        authorization
            .contains("Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request")
    );
    assert!(authorization.contains("SignedHeaders=host;range;x-amz-content-sha256;x-amz-date"));
    assert!(
        authorization.ends_with(
            "Signature=f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"
        )
    );
}

/// The AWS example key `test$file.text` has the canonical URI `/test%24file.text`.
#[test]
fn aws_put_object_example_with_a_reserved_character_is_reproduced() {
    assert_eq!(
        object_url(&endpoint(), "examplebucket", "test$file.text")
            .unwrap()
            .path(),
        "/examplebucket/test%24file.text"
    );
    let url = Url::parse("https://examplebucket.s3.amazonaws.com/test%24file.text").unwrap();
    let mut extra = HeaderMap::new();
    extra.insert(
        reqwest::header::DATE,
        HeaderValue::from_static("Fri, 24 May 2013 00:00:00 GMT"),
    );
    extra.insert(
        HeaderName::from_static("x-amz-storage-class"),
        HeaderValue::from_static("REDUCED_REDUNDANCY"),
    );
    let headers = sign_headers(
        &example_config(),
        "us-east-1",
        &Method::PUT,
        &url,
        b"Welcome to Amazon S3.",
        example_time(),
        extra,
    )
    .unwrap();
    assert_eq!(
        headers.get("x-amz-content-sha256").unwrap(),
        "44ce7dd67c959e0d3524ffac1771dfbba87d2b6b4b4e99e42034a8b803f8b072"
    );
    let authorization = authorization(&headers);
    assert!(
        authorization.contains(
            "SignedHeaders=date;host;x-amz-content-sha256;x-amz-date;x-amz-storage-class"
        )
    );
    assert!(
        authorization.ends_with(
            "Signature=98ad721746da40c64f1a55b78f14c238d841ea1380cd77a1b5971af0ece108bd"
        )
    );
}

#[test]
fn object_paths_percent_encode_every_byte_except_unreserved_characters() {
    let encoded = [
        (':', "%3A"),
        ('=', "%3D"),
        ('+', "%2B"),
        ('(', "%28"),
        (')', "%29"),
        ('!', "%21"),
        ('*', "%2A"),
        ('\'', "%27"),
        ('$', "%24"),
        ('&', "%26"),
        (',', "%2C"),
        (';', "%3B"),
        ('@', "%40"),
        ('^', "%5E"),
        ('|', "%7C"),
        ('[', "%5B"),
        (']', "%5D"),
        (' ', "%20"),
        ('%', "%25"),
        ('?', "%3F"),
        ('#', "%23"),
        ('"', "%22"),
        ('<', "%3C"),
        ('>', "%3E"),
        ('`', "%60"),
        ('{', "%7B"),
        ('}', "%7D"),
        ('á', "%C3%A1"),
    ];
    for (character, escape) in encoded {
        let url = object_url(&endpoint(), "private-files", &format!("a{character}b")).unwrap();
        assert_eq!(url.path(), format!("/private-files/a{escape}b"), "{escape}");
    }

    let unreserved = "AZaz09-._~";
    let url = object_url(&endpoint(), "private-files", &format!("{unreserved}/x")).unwrap();
    assert_eq!(url.path(), format!("/private-files/{unreserved}/x"));
    assert_eq!(
        object_url(&endpoint(), "private-files", SPECIAL_KEY)
            .unwrap()
            .path(),
        SPECIAL_PATH
    );
}

#[test]
fn special_character_keys_match_independent_path_style_signatures() {
    let url = object_url(&endpoint(), "private-files", SPECIAL_KEY).unwrap();
    let headers = headers(
        &example_config(),
        "us-east-1",
        &Method::GET,
        &url,
        &[],
        example_time(),
    )
    .unwrap();
    let authorization = authorization(&headers);
    assert!(authorization.contains("SignedHeaders=host;x-amz-content-sha256;x-amz-date"));
    assert!(
        authorization.ends_with(
            "Signature=581a2f07a8035775c55e30af5ba07255eb7f10d5b30e96ff9b54a66a26bca852"
        )
    );

    let grant = signed_download(
        &example_config(),
        "us-east-1",
        url,
        Duration::from_secs(60),
        example_time(),
    )
    .unwrap();
    let url = Url::parse(grant.expose_url()).unwrap();
    assert_eq!(url.path(), SPECIAL_PATH);
    let signature = url
        .query_pairs()
        .find(|(name, _)| name == "X-Amz-Signature")
        .map(|(_, value)| value.into_owned());
    assert_eq!(
        signature.as_deref(),
        Some("f66c45bcf6903bc0dc2cd7b73807d0abd4c5869f69f9fd2405d9e66b6409fe05")
    );
}

#[test]
fn tenant_identifiers_with_reserved_characters_are_encoded_once() {
    let storage = Storage::s3("private-files", "us-east-1")
        .with_cloud_config(CloudStorageConfig::new(
            CloudCredentials::new("RULLSTTESTACCESS", "rullst-test-secret").unwrap(),
        ))
        .unwrap();
    let membership = TenantMembership::try_new(["acme:prod"]).unwrap();
    let tenant = TenantStorage::from_context(storage, &membership.select("acme:prod").unwrap());
    let grant = tenant
        .signed_download("Report (final).pdf", Duration::from_secs(60))
        .unwrap();
    assert_eq!(
        Url::parse(grant.expose_url()).unwrap().path(),
        "/private-files/tenants/acme%3Aprod/Report%20%28final%29.pdf"
    );
}

#[test]
fn keys_may_fill_1024_bytes_and_grants_may_last_one_to_900_seconds() {
    assert_eq!(validate_key(&"k".repeat(1_024)), Ok(()));
    assert_eq!(
        validate_key(&"k".repeat(1_025)),
        Err(CloudError::InvalidKey)
    );
    let url = Url::parse("https://s3.us-east-1.amazonaws.com/private-files/file").unwrap();
    for seconds in [1, 900] {
        let grant = signed_download(
            &example_config(),
            "us-east-1",
            url.clone(),
            Duration::from_secs(seconds),
            example_time(),
        );
        assert!(grant.is_ok(), "{seconds}");
    }
}

/// The AWS PUT example's headers, other than the ones the signer adds.
fn aws_put_extra() -> HeaderMap {
    let mut extra = HeaderMap::new();
    extra.insert(
        reqwest::header::DATE,
        HeaderValue::from_static("Fri, 24 May 2013 00:00:00 GMT"),
    );
    extra.insert(
        HeaderName::from_static("x-amz-storage-class"),
        HeaderValue::from_static("REDUCED_REDUNDANCY"),
    );
    extra
}

#[tokio::test]
async fn a_prepared_body_reproduces_the_aws_put_example() {
    let url = Url::parse("https://examplebucket.s3.amazonaws.com/test%24file.text").unwrap();
    let body = SignedBody::prepare(b"Welcome to Amazon S3.").await.unwrap();
    assert_eq!(body.bytes, b"Welcome to Amazon S3.");
    let prepared = sign_with_payload(
        &example_config(),
        "us-east-1",
        &Method::PUT,
        &url,
        body.sha256,
        example_time(),
        aws_put_extra(),
    )
    .unwrap();
    assert!(
        authorization(&prepared).ends_with(
            "Signature=98ad721746da40c64f1a55b78f14c238d841ea1380cd77a1b5971af0ece108bd"
        )
    );
}

#[tokio::test]
async fn prepared_bodies_sign_exactly_like_inline_hashing_on_both_sides_of_the_threshold() {
    let url = object_url(&endpoint(), "private-files", SPECIAL_KEY).unwrap();
    for len in [0, 1, INLINE_HASH_MAX, INLINE_HASH_MAX + 1, 3 * 1024 * 1024] {
        let bytes: Vec<u8> = (0..len).map(|index| (index % 251) as u8).collect();
        for method in [Method::PUT, Method::POST] {
            let inline = headers(
                &example_config(),
                "us-east-1",
                &method,
                &url,
                &bytes,
                example_time(),
            )
            .unwrap();
            let body = SignedBody::prepare(&bytes).await.unwrap();
            assert_eq!(body.bytes, bytes);
            let prepared = headers_with_payload(
                &example_config(),
                "us-east-1",
                &method,
                &url,
                body.sha256,
                example_time(),
                HeaderMap::new(),
            )
            .unwrap();
            assert_eq!(prepared, inline, "{method} of {len} bytes");
        }
    }
}

/// Whether another task of a single-threaded runtime ran while `len` bytes
/// were prepared.
async fn worker_ran_during_prepare(len: usize) -> bool {
    let ran = Arc::new(AtomicBool::new(false));
    let flag = ran.clone();
    let probe = tokio::spawn(async move { flag.store(true, Ordering::SeqCst) });
    SignedBody::prepare(&vec![7; len]).await.unwrap();
    let ran_during = ran.load(Ordering::SeqCst);
    probe.await.unwrap();
    ran_during
}

#[tokio::test(flavor = "current_thread")]
async fn bodies_above_64_kib_are_hashed_off_the_worker_thread() {
    assert_eq!(INLINE_HASH_MAX, 65_536);
    // Hashed inline, the body leaves the worker no chance to run the probe.
    assert!(!worker_ran_during_prepare(INLINE_HASH_MAX).await);
    // On the blocking pool, the worker runs the probe while it waits (a
    // 4 MiB hash takes milliseconds, so the wait is never already over).
    assert!(worker_ran_during_prepare(4 * 1024 * 1024).await);
}
