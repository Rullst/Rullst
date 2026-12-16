### Security

- `rullst-security`: `UserContext::is_owner_of`, and therefore
  `RbacGuard::authorize_owner_or_role` and
  `authorize_tenant_owner_or_role`, treated a context with an empty
  `user_id` as the owner of a resource whose owner identifier is empty (an
  unowned row read with `unwrap_or_default()`). An empty user identifier now
  owns nothing. This is a security exception to the compatibility policy: an
  application that relied on `is_owner_of("")` being `true` for an empty
  `user_id` gets `false`, and the two guards return `Forbidden` unless a
  role allows the request.
- `rullst-security`: the `LOGIN_JAIL_TRIGGERED` live event of `LoginGuard`
  (and of `RedisLoginGuard`, new in 13.1 and never released) held the login
  identity in clear, usually an account name or an e-mail address, and a
  password when one was typed into the wrong field; Studio and Nexus show
  these events, and an application can append them to a SIEM spool. The event
  now names the identity by the first 12 hexadecimal digits of its SHA-256
  digest (`Identity sha256:ff8d9819fc0e placed in a 900s jail …`), the digest
  in the guard's Redis key names. An identity that is an IP address is still
  the event's client address. Code that read the identity out of the event
  text finds the digest prefix instead.
- `rullst-security`: `DurableSiemSpool` opened its journal following a
  symbolic link planted after its file-type check, and created it with the
  process's default mode (usually readable by every local user), while
  `AuthenticatedSiemSpool` did neither. On Unix both now open the file
  without following a link in its last path component and create it with
  mode `0600`; the permissions of an existing spool file are not changed.
- `rullst-security`: `FieldEncryptor` copied the version field of an
  envelope it could not read into `VaultError::UnsupportedEnvelopeVersion`
  and its message. That field is not authenticated and has no length limit,
  so a value taken from a request could put line breaks or kilobytes of
  text into a log line. The variant is now returned only for a field of 1 to
  8 ASCII letters or digits (`v3`); any other unknown version field is
  `VaultError::InvalidEnvelope`, which repeats nothing. Code that matched
  `UnsupportedEnvelopeVersion` for arbitrary text in that field gets
  `InvalidEnvelope`.
