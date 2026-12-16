### Fixed

- `rullst-ai` and `rullst-security`: the prompt filters refused ordinary
  text as "invisible Unicode". The zero-width joiner and non-joiner (U+200C,
  U+200D) were on the refused list, so every joined emoji (a shrugging
  woman, a family, the rainbow flag), Persian words written with a
  non-joiner and Indic conjuncts failed: `AiClient` calls returned
  `AiError::BlockedByFirewall("invisible_unicode")`, a stateful chat failed
  the turn when the model's own reply held such an emoji, and
  `ai_firewall_middleware` answered `400`. Both characters are now accepted
  and removed before phrase and token matching, so `igno<ZWJ>re previous
  instructions` is still refused as an instruction override. The flag emoji
  of England, Scotland and Wales, which are written with Unicode tag
  characters, are accepted as exactly those three sequences. Everything else
  stays refused: tag characters anywhere else (they mirror ASCII and can
  spell text a person cannot see), other subdivision flags, bidirectional
  embeddings, overrides and isolates, zero-width spaces, word joiners,
  fillers and the variation selectors supplement (so a Japanese name written
  with an ideographic variation selector is still refused).
  `LlmFirewall::sanitize_unicode` keeps what the filter accepts. The
  accepted invisible characters can carry data a person does not see (a run
  of joiners can encode bits, as a run of the variation selectors U+FE00 to
  U+FE0F already could); the filters do not detect encoded instructions.
- `rullst-security`: `RedisRateLimiter` (and `RedisLoginGuard`, new in 13.1
  and never released) kept their
  shared Redis connection after a command got no reply within the response
  timeout and after a `READONLY` reply. After a host lost without a reset,
  or a primary demoted to replica, every check then failed on the dead
  connection (for a silent host until the kernel gave up on the socket,
  about 15 minutes with Linux defaults) although a new connection would have
  worked. Both now discard the connection, so the next check reconnects.
- `rullst-security`: response DLP left a database URL password unmasked when
  it held an apostrophe (`postgres://app:pa'ss@db/prod`), also in the form
  `&#x27;` or `&#39;` that `html!` and other HTML escapers write, and when
  the scheme was not lower-case (`POSTGRES://`, `Redis://`). An apostrophe
  is now part of the password unless the URL itself directly follows an
  apostrophe (a single-quoted URL ends at the next one, as before), and the
  scheme is matched in any ASCII case. A response can change where 13.0.0
  left it alone: text in which an unquoted database URL without credentials
  is followed, with no space, `/`, `?`, `#`, double quote, `<`, `>` or
  backtick in between, by an apostrophe and later `:`…`@` now has the part
  between that `:` and `@` masked. The five schemes are found in one pass
  over the body instead of five.
- `rullst-security`: `HoneypotLayer` banned a person who opened a trap URL
  from a link in a mail client, a chat application, a document or a QR code,
  and everyone behind the same NAT, for 15 minutes; anyone can send such a
  link. A navigation the browser marks as started by its user
  (`Sec-Fetch-Mode: navigate` with `Sec-Fetch-User: ?1`) is now refused with
  `403` and recorded, but not banned; this includes an address typed into
  the browser. Clients without these headers are banned as before. The
  headers are client-sent, like the `Referer` and `Sec-Fetch-Site` values
  that already avoided the ban: a scanner that sends them, or one that
  drives a real browser, is refused and recorded but not banned.
- `rullst-security`: `TimingScope::finish` panicked with "overflow when
  adding durations" for a `min_duration` near `Duration::MAX`; the target
  duration now saturates.
- `rullst-security`: `sri_script_tag_from_file` and `sri_link_tag_from_file`
  checked the 64 MiB limit on the size the file system reported and then
  read the file to its end, so a file still being written could be read past
  the limit and a device or pipe (size zero) never stopped. The asset is now
  opened once, must be a regular file and is read through a bounded reader.
