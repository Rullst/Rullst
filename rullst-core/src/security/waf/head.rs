//! Screening the request line and headers: inline when they are small, on
//! Tokio's blocking pool, as a large body is (the `blocking` module), when
//! the parts screened add up to more than 64 KiB.

use super::blocking::{SCREENING_WAIT, off_worker, screening_permits, screens_off_worker};
use super::budget::Budget;
use super::text::{contains_malicious_pattern, inspect, path_contains_traversal};
use super::{Rule, Ruleset, security_config, user_agent_is_blocked};
use axum::extract::Request;
use axum::http::{HeaderValue, Uri, header};

/// The first rule that the request line or headers break: the `User-Agent`
/// blocklist, traversal in the path, then signatures in the query, the
/// `Referer` and each cookie pair.
///
/// When the path, query, `User-Agent`, `Referer` and cookies add up to more
/// than 64 KiB, they are screened on Tokio's blocking pool (the URI and
/// header values are shared, reference-counted clones; only the blocklist is
/// copied) with
/// the permits and the five-second wait of a large body; a head that waited
/// that long is refused with [`Rule::BodyScreeningBusy`]. The verdict is the
/// same in both places.
///
/// The future borrows nothing of `req`, so a caller can hold it across its
/// own awaits.
pub(super) fn screen_head(
    req: &Request,
    rules: Ruleset,
) -> impl Future<Output = Option<Rule>> + Send + 'static {
    let blocklist = &security_config(req).user_agent_blocklist;
    let headers = req.headers();
    // Only the first `User-Agent` and `Referer` values are screened, as
    // `HeaderMap::get` returns them, and every `Cookie` value.
    let uri = req.uri();
    let user_agent = headers.get(header::USER_AGENT);
    let referer = headers.get(header::REFERER);
    let cookies = headers.get_all(header::COOKIE);
    let screening = if screens_off_worker(screened_bytes(uri, user_agent, referer, cookies.iter()))
    {
        Screening::OffWorker(Box::new(OwnedHead {
            uri: uri.clone(),
            user_agent: user_agent.cloned(),
            referer: referer.cloned(),
            cookies: cookies.iter().cloned().collect(),
            blocklist: blocklist.clone(),
        }))
    } else {
        Screening::Done(screen(
            uri,
            user_agent,
            referer,
            cookies.iter(),
            blocklist,
            rules,
        ))
    };
    async move {
        match screening {
            Screening::Done(verdict) => verdict,
            Screening::OffWorker(head) => {
                off_worker(screening_permits(), SCREENING_WAIT, move || {
                    screen(
                        &head.uri,
                        head.user_agent.as_ref(),
                        head.referer.as_ref(),
                        head.cookies.iter(),
                        &head.blocklist,
                        rules,
                    )
                })
                .await
            }
        }
    }
}

/// A head screened in place, or what a blocking task screens: shared clones
/// of its screened parts and a copy of the `User-Agent` blocklist.
enum Screening {
    Done(Option<Rule>),
    OffWorker(Box<OwnedHead>),
}

struct OwnedHead {
    uri: Uri,
    user_agent: Option<HeaderValue>,
    referer: Option<HeaderValue>,
    cookies: Vec<HeaderValue>,
    blocklist: Vec<String>,
}

/// The bytes [`screen`] reads: the path and query, the `User-Agent`, the
/// `Referer` and the cookies.
fn screened_bytes<'a>(
    uri: &Uri,
    user_agent: Option<&HeaderValue>,
    referer: Option<&HeaderValue>,
    cookies: impl Iterator<Item = &'a HeaderValue>,
) -> usize {
    let target = uri
        .path_and_query()
        .map_or(0, |target| target.as_str().len());
    cookies.fold(
        target
            .saturating_add(user_agent.map_or(0, HeaderValue::len))
            .saturating_add(referer.map_or(0, HeaderValue::len)),
        |total, cookie| total.saturating_add(cookie.len()),
    )
}

/// The first rule these parts break.
///
/// Header values are decoded lossily: an obs-text byte (0x80-0xFF) that
/// `to_str` rejects must not hide the rest of the value from inspection.
fn screen<'a>(
    uri: &Uri,
    user_agent: Option<&HeaderValue>,
    referer: Option<&HeaderValue>,
    mut cookies: impl Iterator<Item = &'a HeaderValue>,
    blocklist: &[String],
    rules: Ruleset,
) -> Option<Rule> {
    if let Some(ua) = user_agent.map(|value| String::from_utf8_lossy(value.as_bytes()))
        && user_agent_is_blocked(&ua, blocklist)
    {
        return Some(Rule::UserAgent);
    }

    if path_contains_traversal(uri.path(), rules) {
        return Some(Rule::PathTraversal);
    }
    if uri
        .query()
        .is_some_and(|query| contains_malicious_pattern(query, rules))
    {
        return Some(Rule::Query);
    }
    if referer.is_some_and(|value| {
        contains_malicious_pattern(&String::from_utf8_lossy(value.as_bytes()), rules)
    }) {
        return Some(Rule::Referer);
    }

    // Each cookie pair is inspected on its own: the `; ` pair separator is
    // header syntax, so a later cookie named like a command (`ls`, `id`)
    // must not read as a chained shell command.
    cookies
        .any(|cookies| {
            let budget = Budget::of(cookies.len());
            String::from_utf8_lossy(cookies.as_bytes())
                .split(';')
                .any(|pair| inspect(pair.trim(), rules, &budget))
        })
        .then_some(Rule::Cookie)
}

#[cfg(test)]
#[path = "head_tests.rs"]
mod tests;
