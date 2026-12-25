//! Context-specific runtime guards and compile-time probes for `html!`.
//!
//! `html!` applies HTML escaping everywhere, which does not protect:
//! - htmx `hx-vals`, `hx-headers` and `hx-request` (`data-` prefixed too),
//!   where htmx runs a `js:` or `javascript:` prefix as JavaScript
//!   (`rullst_htmx_json_attr` replaces such prefixes with `{}` at runtime
//!   while keeping valid JSON). htmx evaluates the whole of `hx-vars`, prefix
//!   or not, so no replacement could keep a dynamic value working: it is an
//!   attribute for trusted values only and is written as given;
//! - `to`, `from` and `values` of SVG's `<set>` and `<animate>`, which a
//!   browser can write into the `href` of a link (`rullst_animated_url_attr`
//!   replaces a value that holds a script URL with `#` at runtime);
//! - `srcdoc` attributes, whose value the browser entity-decodes and parses
//!   as an HTML document (non-`Markup` dynamic values raise a deprecation
//!   warning at the expression);
//! - dynamic bodies of `<script>` and `<style>` elements (non-`RawHtml`/
//!   `Markup` dynamic values raise a deprecation warning at the expression).

use proc_macro2::TokenStream;
use quote::quote;

/// Whether `name` is an htmx JSON attribute (`hx-vals`, `hx-headers`,
/// `hx-request`, or their `data-` prefixed forms) where htmx evaluates a
/// `js:` or `javascript:` prefix as JavaScript.
pub fn is_htmx_json_attribute(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let unprefixed = lower.strip_prefix("data-").unwrap_or(&lower);
    matches!(unprefixed, "hx-vals" | "hx-headers" | "hx-request")
}

/// Whether `name` on `tag` is a value SVG animation writes into another
/// attribute, which `attributeName` may name as `href`: `to`, `from` or
/// `values` on `<set>` or `<animate>` (any ASCII case). The attribute it
/// animates is not looked up, because it may be dynamic too.
pub fn is_animated_url_attribute(tag: &str, name: &str) -> bool {
    ["set", "animate"]
        .iter()
        .any(|element| tag.eq_ignore_ascii_case(element))
        && ["to", "from", "values"]
            .iter()
            .any(|attribute| name.eq_ignore_ascii_case(attribute))
}

/// Local helper emitted once into an expansion with dynamic SVG animation
/// values. The escaped value has just been written to `buffer` from `start`;
/// it is replaced with `#` when it, or an item of the `;`-separated list that
/// `values` takes, has a `javascript:` or `vbscript:` scheme. The scheme is
/// read as in `rullst_url_attr`. The list is split after escaping, so the `;`
/// of a character reference starts an item too. A `data:` URL is kept: an
/// `<image>` may be animated to one, and a page opened from one has an opaque
/// origin, so it cannot act on the application's page.
pub fn animated_url_guard_tokens() -> TokenStream {
    quote! {
        #[inline]
        fn rullst_animated_url_attr(buffer: &mut String, start: usize) {
            let value = buffer.get(start..).unwrap_or_default();
            let script = value.split(';').any(|item| {
                let url = item
                    .bytes()
                    .skip_while(|byte| *byte <= b' ')
                    .filter(|byte| !::core::matches!(byte, b'\t' | b'\n' | b'\r'))
                    .map(|byte| byte.to_ascii_lowercase());
                ["javascript:", "vbscript:"]
                    .iter()
                    .any(|scheme| url.clone().take(scheme.len()).eq(scheme.bytes()))
            });
            if script {
                buffer.truncate(start);
                buffer.push('#');
            }
        }
    }
}

/// Whether `name` is the `srcdoc` attribute (any ASCII case).
pub fn is_srcdoc_attribute(name: &str) -> bool {
    name.eq_ignore_ascii_case("srcdoc")
}

/// Whether `tag` is a raw-text HTML element (`<script>` or `<style>`) whose
/// body HTML escaping cannot make safe for dynamic text.
pub fn is_raw_text_element(tag: &str) -> bool {
    tag.eq_ignore_ascii_case("script") || tag.eq_ignore_ascii_case("style")
}

/// Local helper emitted once into an expansion with dynamic `hx-vals`,
/// `hx-headers` or `hx-request` attributes. The escaped value has just been
/// written to `buffer` from `start`; a `js:` or `javascript:` prefix is
/// replaced with `{}`. Before the prefix it skips C0 controls, spaces and
/// every other character JavaScript's `String.prototype.trim()` strips
/// (U+00A0, U+1680, U+2000 to U+200A, U+2028, U+2029, U+202F, U+205F,
/// U+3000, U+FEFF, and U+180E, which engines with Unicode tables older than
/// 6.3 also strip), because htmx 2.0.11 reads the value with `trim()` before
/// it looks for the prefix; inside the prefix it ignores tab, LF and CR.
/// Entity references written inside an explicit `RawHtml` value are not
/// decoded, so such a value is trusted as written.
pub fn htmx_json_guard_tokens() -> TokenStream {
    quote! {
        #[inline]
        fn rullst_htmx_json_attr(buffer: &mut String, start: usize) {
            let mut prefix = [0u8; 10];
            let mut len = 0usize;
            let value = buffer.get(start..).unwrap_or_default();
            let value = value.trim_start_matches(|c: char| {
                c <= ' '
                    || ::core::matches!(
                        c,
                        '\u{a0}'
                            | '\u{1680}'
                            | '\u{180e}'
                            | '\u{2000}'..='\u{200a}'
                            | '\u{2028}'
                            | '\u{2029}'
                            | '\u{202f}'
                            | '\u{205f}'
                            | '\u{3000}'
                            | '\u{feff}'
                    )
            });
            for byte in value.bytes() {
                match byte {
                    b'\t' | b'\n' | b'\r' => {}
                    b':' => {
                        let prefix = &prefix[..len];
                        if prefix == b"js" || prefix == b"javascript" {
                            buffer.truncate(start);
                            buffer.push_str("{}");
                        }
                        return;
                    }
                    b'a'..=b'z' | b'A'..=b'Z' if len < prefix.len() => {
                        prefix[len] = byte.to_ascii_lowercase();
                        len += 1;
                    }
                    _ => return,
                }
            }
        }
    }
}

/// Local probe emitted once into an expansion with dynamic or conditional
/// `srcdoc` attributes. `rullst::html::Markup` (which is already escaped and
/// then attribute-escaped once more for `srcdoc`) passes without warning; any
/// other value raises a compile-time deprecation warning at the expression.
pub fn srcdoc_probe_tokens() -> TokenStream {
    quote! {
        struct RullstSrcdocValue<'a, T: ?Sized>(&'a T);
        trait RullstTrustedSrcdocValue {
            #[inline(always)]
            fn rullst_srcdoc_value(&self) {}
        }
        impl RullstTrustedSrcdocValue for RullstSrcdocValue<'_, rullst::html::Markup> {}
        impl RullstTrustedSrcdocValue for RullstSrcdocValue<'_, &rullst::html::Markup> {}
        impl RullstTrustedSrcdocValue
            for RullstSrcdocValue<'_, ::core::option::Option<rullst::html::Markup>> {}
        impl RullstTrustedSrcdocValue
            for RullstSrcdocValue<'_, &::core::option::Option<rullst::html::Markup>> {}
        impl RullstTrustedSrcdocValue
            for RullstSrcdocValue<'_, ::core::option::Option<&rullst::html::Markup>> {}
        impl RullstTrustedSrcdocValue
            for RullstSrcdocValue<'_, &::core::option::Option<&rullst::html::Markup>> {}
        trait RullstUntrustedSrcdocValue {
            #[deprecated(
                note = "`srcdoc` decodes HTML entities and parses the attribute as an HTML \
                        document, so HTML escaping cannot make dynamic text safe: pass a static \
                        string, a sandboxed `src` route, or a `rullst::html::Markup` built with \
                        `html!`"
            )]
            #[inline(always)]
            fn rullst_srcdoc_value(&self) {}
        }
        impl<T: ?Sized> RullstUntrustedSrcdocValue for &RullstSrcdocValue<'_, T> {}
    }
}

/// Local probe emitted once into an expansion with dynamic values inside
/// `<script>` or `<style>` bodies. Explicit `rullst::html::RawHtml` /
/// `Markup` pass without warning; any other dynamic value raises a
/// compile-time deprecation warning at the expression.
pub fn raw_element_probe_tokens() -> TokenStream {
    quote! {
        struct RullstRawElementValue<'a, T: ?Sized>(&'a T);
        trait RullstTrustedRawElementValue {
            #[inline(always)]
            fn rullst_raw_element_value(&self) {}
        }
        impl RullstTrustedRawElementValue for RullstRawElementValue<'_, rullst::html::RawHtml> {}
        impl RullstTrustedRawElementValue for RullstRawElementValue<'_, &rullst::html::RawHtml> {}
        impl RullstTrustedRawElementValue for RullstRawElementValue<'_, rullst::html::Markup> {}
        impl RullstTrustedRawElementValue for RullstRawElementValue<'_, &rullst::html::Markup> {}
        trait RullstUntrustedRawElementValue {
            #[deprecated(
                note = "HTML escaping does not make dynamic values safe inside `<script>` or \
                        `<style>`: write a static string literal, pass data through `data-*` \
                        attributes or a JSON endpoint, or wrap the application's own text in \
                        `rullst::html::Markup::from_trusted(…)` or `rullst::html::RawHtml`"
            )]
            #[inline(always)]
            fn rullst_raw_element_value(&self) {}
        }
        impl<T: ?Sized> RullstUntrustedRawElementValue for &RullstRawElementValue<'_, T> {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifiers_match_case_insensitively_and_reject_neighbors() {
        for name in [
            "hx-vals",
            "HX-VALS",
            "data-hx-vals",
            "DATA-HX-VALS",
            "hx-headers",
            "Hx-Headers",
            "data-hx-headers",
            "hx-request",
            "HX-Request",
            "data-hx-request",
        ] {
            assert!(is_htmx_json_attribute(name), "{name}");
        }
        for name in [
            "hx-val",
            "hx-vals-extra",
            "headers",
            "data-vals",
            "x-vals",
            "hx-vars",
            "hx-requests",
            "request",
        ] {
            assert!(!is_htmx_json_attribute(name), "{name}");
        }

        assert!(is_srcdoc_attribute("srcdoc"));
        assert!(is_srcdoc_attribute("SRCDOC"));
        assert!(is_srcdoc_attribute("SrcDoc"));
        assert!(!is_srcdoc_attribute("src"));
        assert!(!is_srcdoc_attribute("data-srcdoc"));

        for tag in ["script", "SCRIPT", "Script", "style", "STYLE", "Style"] {
            assert!(is_raw_text_element(tag), "{tag}");
        }
        for tag in ["div", "noscript", "styles", "scripture"] {
            assert!(!is_raw_text_element(tag), "{tag}");
        }
    }
}
