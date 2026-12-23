### Security

- The `User` model that `cargo rullst auth` writes marks `password_hash` with
  `#[orm(hidden)]`, as the SaaS starter's already did, so `to_json()`, audit
  rows and model events leave the hash out. Add the attribute to a model
  generated earlier; `cargo rullst upgrade` names the line
  (`V13-PASSWORD-HASH-HIDDEN`).
