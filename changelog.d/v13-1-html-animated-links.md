### Security

- `html!` checks the addresses an SVG animation can write into a link: a
  dynamic `to`, `from` or `values` on `<set>` or `<animate>` with a
  `javascript:` or `vbscript:` scheme renders as `#`, like `href={url}` does.
  Other animation values are written as before.
- The internationalization guide says that arguments of an `_html` message are
  escaped but a URL's scheme is not checked, and shows how to write such links.
