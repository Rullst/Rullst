### Changed

- `#[orm(encrypted)]` fields and `SecretString` columns no longer read and
  parse `./.env` for every value encrypted or decrypted when a
  `RULLST_ENCRYPTION_KEY*` setting is not in the process environment
  (`RULLST_ENCRYPTION_KEY_ID` is optional, so most applications fell through
  to the file on every value), and no longer decode the key and run the AES
  key schedule for every value. The settings are still looked up on every
  call; each thread reuses the parsed `.env` while one `metadata` call finds
  the file unchanged, and the cipher of each exact key value. A changed
  variable and an edited, created or deleted `.env` still take effect on the
  next call; a `.env` changed less than two seconds before it was read is
  read again on the next lookup, so a quick same-size edit is not missed.
  Limits on Windows and on NFS/FUSE mounts with attribute caching are in
  the field-encryption section of the specification. A cached cipher's
  AES-256 key schedule is wiped when it is dropped (`aes-gcm`'s `zeroize`
  feature).
- A tracked `save()` that reads the row back no longer decrypts the
  encrypted columns it has just written; it decrypts only the stored values
  the handle takes, before taking any.
