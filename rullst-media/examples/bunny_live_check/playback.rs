//! Fetches of signed playback URLs: the grant must open the video, and the
//! same URL without its token or with one character of the token changed
//! must be refused. Bodies are dropped unread.
use crate::tus::failure;
use reqwest::Client;

/// The HTTP status of a GET, or why the request failed.
pub async fn status(client: &Client, url: &str, range: bool) -> Result<u16, String> {
    let mut request = client.get(url);
    if range {
        request = request.header("Range", "bytes=0-1023");
    }
    let response = request.send().await.map_err(|e| failure(&e))?;
    Ok(response.status().as_u16())
}

/// `url` with the first character after `marker` changed, or `None`.
pub fn tampered(url: &str, marker: &str) -> Option<String> {
    let at = url.find(marker)? + marker.len();
    let current = url[at..].chars().next()?;
    let replacement = if current == 'A' || current == '0' {
        'B'
    } else if current.is_ascii_digit() {
        '0'
    } else {
        'A'
    };
    let mut changed = url.to_owned();
    changed.replace_range(at..at + current.len_utf8(), &replacement.to_string());
    Some(changed)
}

/// PASS detail for a fetch that must succeed.
pub fn opened(result: &Result<u16, String>) -> (bool, String) {
    match result {
        Ok(code @ (200 | 206)) => (true, format!("HTTP {code}")),
        Ok(code) => (false, format!("HTTP {code}")),
        Err(reason) => (false, reason.clone()),
    }
}

/// PASS detail for a fetch that must be refused.
pub fn refused(result: &Result<u16, String>) -> (bool, String) {
    match result {
        Ok(code @ 400..=499) => (true, format!("HTTP {code}")),
        Ok(code) => (
            false,
            format!("HTTP {code}; is token authentication enabled for the library and pull zone?"),
        ),
        Err(reason) => (false, reason.clone()),
    }
}
