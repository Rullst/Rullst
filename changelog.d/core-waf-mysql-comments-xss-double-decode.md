### Added
- `rullst-core`: Core WAF rules that apply only with `[app] behavior = "13.1"`
  (written by `cargo rullst new`; an application that upgrades from 13.0 keeps
  the 13.0.0 signatures and its single percent-decoding pass until it sets
  it). They add to the 13.0.0 rules, which all still apply: `<svg` followed by
  a space, `/`, `>` or the end of the text; the event-handler attributes
  `onload`, `onerror`, `onfocus` and `onmouseover` at a word start followed by
  optional spaces and `=` (13.0.0 matched only the substrings `onload=` and
  `onerror=`); numeric HTML character references of printable ASCII, decoded
  before matching (`&#106;avascript:`, `&#x6a;avascript:`, with leading zeros
  or without the `;`); a bounded second percent-decoding pass of the query,
  `Referer`, cookies, bodies and, for traversal, the path (`%253cscript`); and
  the content of MySQL executable comments, checked in place of the comment
  (`/*!50000 union*/ /*!50000 select*/`). Every closed comment, an executable
  one included, also still separates what surrounds it, as in 13.0.0
  (`union/*!99999 x*/select` is refused under both settings). These rules
  refuse ordinary content that 13.0.0 accepted: an inline SVG icon in a form
  or JSON field, `window.onload = init` or `<input onFocus={…} />` in a code
  sample, `&#39; or &#39;1&#39;=&#39;1`, a pasted URL that is already
  percent-encoded. Before opting in, run the application in development with
  the setting: the report-only WAF logs the rule and path of each request it
  would refuse; `[security] waf_body_exempt_paths` exempts a route's body,
  and a match in the query string, the path, a cookie or the `Referer` has no
  exemption. `Server` reads the setting from `Rullst.toml`; `waf_middleware`
  and `apply_security_baseline` mounted by hand read a
  `config::BehaviorVersion` request extension
  (`.layer(Extension(BehaviorVersion::V13_1))`), else
  `RullstConfig::global()`. See "WAF rules added in 13.1" in the security
  layers guide and "Upgrading a 13.0 application to 13.1" in the migration
  guide.
