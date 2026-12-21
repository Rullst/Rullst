//! Fetches of signed playback URLs: the grant must open the video, and the
//! same URL without its token or with one character of the token changed
//! must be refused. Bodies are dropped unread, except an HTML page's title:
//! Bunny's player answers a refused embed with HTTP 200 and an error page
//! titled with the status.
use crate::tus::failure;
use reqwest::Client;

/// The HTTP status of a GET, or why the request failed. An HTML page of
/// status 200 whose title is a 4xx or 5xx status counts as that status.
pub async fn status(client: &Client, url: &str, range: bool) -> Result<u16, String> {
    let mut request = client.get(url);
    if range {
        request = request.header("Range", "bytes=0-1023");
    }
    let response = request.send().await.map_err(|e| failure(&e))?;
    let code = response.status().as_u16();
    let html = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("text/html"));
    if code != 200 || !html {
        return Ok(code);
    }
    let body = response.text().await.map_err(|e| failure(&e))?;
    Ok(error_page(&body).unwrap_or(code))
}

/// The status an error page states in its `<title>`, if it is 400 to 599.
fn error_page(body: &str) -> Option<u16> {
    let start = body.find("<title>")? + "<title>".len();
    let end = start + body[start..].find("</title>")?;
    let code = body[start..end].trim().parse::<u16>().ok()?;
    (400..=599).contains(&code).then_some(code)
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

#[cfg(test)]
mod tests {
    use super::error_page;

    #[test]
    fn an_error_page_title_is_its_status() {
        assert_eq!(error_page("<html><title>403</title></html>"), Some(403));
        assert_eq!(error_page("<title> 404 </title>"), Some(404));
        assert_eq!(error_page("<title>Player</title>"), None);
        assert_eq!(error_page("<title>200</title>"), None);
        assert_eq!(error_page("no title"), None);
    }
}
