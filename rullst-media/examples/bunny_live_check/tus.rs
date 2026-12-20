//! The TUS 1.0 upload that `BUNNY_UPLOAD_MODULE` performs in a browser,
//! repeated with the same endpoint, headers and checks: create the upload,
//! read its offset, then send the bytes in chunks of at most 1 MiB.
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::{Client, Method, Response, Url};
use rullst_media::{UploadGrant, UploadProtocol};

const ENDPOINT: &str = "https://video.bunnycdn.com/tusupload";
const CHUNK: usize = 1024 * 1024;

/// Describes a failed request without its URL, which carries no secret here
/// but does carry the account's video id.
pub fn failure(error: &reqwest::Error) -> String {
    if error.is_timeout() {
        "request timed out".into()
    } else if error.is_connect() {
        "connection failed".into()
    } else {
        "request failed".into()
    }
}

async fn send(
    client: &Client,
    grant: &UploadGrant,
    method: Method,
    url: &str,
    headers: &[(&str, String)],
    body: Option<Vec<u8>>,
) -> Result<Response, String> {
    let mut request = client
        .request(method, url)
        .header("Tus-Resumable", "1.0.0")
        .header("AuthorizationSignature", grant.expose_signature())
        .header("AuthorizationExpire", grant.expires_at.to_string())
        .header("LibraryId", grant.library.value().to_string())
        .header("VideoId", grant.video.as_str());
    for (name, value) in headers {
        request = request.header(*name, value);
    }
    if let Some(body) = body {
        request = request.body(body);
    }
    request.send().await.map_err(|e| failure(&e))
}

fn version(response: &Response, step: &str) -> Result<(), String> {
    match response.headers().get("Tus-Resumable") {
        Some(v) if v == "1.0.0" => Ok(()),
        _ => Err(format!("{step}: missing Tus-Resumable 1.0.0")),
    }
}

fn number(response: &Response, header: &str, step: &str) -> Result<u64, String> {
    response
        .headers()
        .get(header)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
        .ok_or_else(|| format!("{step}: invalid {header}"))
}

/// Uploads `bytes` with `grant`; returns the HTTP statuses, in order.
pub async fn upload(
    client: &Client,
    grant: &UploadGrant,
    title: &str,
    mime: &str,
    bytes: &[u8],
) -> Result<Vec<u16>, String> {
    if grant.protocol != UploadProtocol::Tus || grant.endpoint != ENDPOINT {
        return Err("the grant is not a Bunny TUS grant".into());
    }
    let mut statuses = Vec::new();
    let metadata = format!(
        "filetype {},title {}",
        STANDARD.encode(mime),
        STANDARD.encode(title)
    );
    let length = bytes.len().to_string();
    let created = send(
        client,
        grant,
        Method::POST,
        ENDPOINT,
        &[("Upload-Length", length), ("Upload-Metadata", metadata)],
        None,
    )
    .await?;
    statuses.push(created.status().as_u16());
    if created.status().as_u16() != 201 {
        return Err(format!(
            "create answered HTTP {}",
            created.status().as_u16()
        ));
    }
    version(&created, "create")?;
    let location = created
        .headers()
        .get("Location")
        .and_then(|v| v.to_str().ok())
        .ok_or("create: no Location")?;
    let base = Url::parse(ENDPOINT).map_err(|_| "internal endpoint refused")?;
    let target = base
        .join(location)
        .map_err(|_| "create: invalid Location")?;
    if target.origin() != base.origin()
        || !target.path().starts_with("/tusupload/")
        || target.query().is_some()
        || target.fragment().is_some()
    {
        return Err("create: Location outside the upload endpoint".into());
    }
    let url = target.to_string();
    let head = send(client, grant, Method::HEAD, &url, &[], None).await?;
    statuses.push(head.status().as_u16());
    if ![200, 204].contains(&head.status().as_u16()) {
        return Err(format!(
            "offset read answered HTTP {}",
            head.status().as_u16()
        ));
    }
    version(&head, "offset read")?;
    let mut offset = number(&head, "Upload-Offset", "offset read")?;
    if number(&head, "Upload-Length", "offset read")? != bytes.len() as u64 {
        return Err("offset read: Upload-Length differs".into());
    }
    while offset < bytes.len() as u64 {
        let start = usize::try_from(offset).map_err(|_| "offset out of range")?;
        let end = (start + CHUNK).min(bytes.len());
        let patch = send(
            client,
            grant,
            Method::PATCH,
            &url,
            &[
                ("Content-Type", "application/offset+octet-stream".into()),
                ("Upload-Offset", start.to_string()),
            ],
            Some(bytes[start..end].to_vec()),
        )
        .await?;
        statuses.push(patch.status().as_u16());
        if patch.status().as_u16() != 204 {
            return Err(format!("chunk answered HTTP {}", patch.status().as_u16()));
        }
        version(&patch, "chunk")?;
        offset = number(&patch, "Upload-Offset", "chunk")?;
        if offset != end as u64 {
            return Err("chunk: Upload-Offset differs".into());
        }
    }
    Ok(statuses)
}
