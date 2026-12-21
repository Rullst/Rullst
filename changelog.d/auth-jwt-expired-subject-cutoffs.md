### Fixed

- `rullst-auth`: the in-memory and SQLite JWT revocation stores now remove a subject cutoff that `revoke_token` recorded when a subject's token rows were full, once the cutoff is older than the longest token lifetime (30 days) plus 5 minutes. Every token such a cutoff could reject has expired by then, so revocation results do not change; a store no longer fills with these rows and refuses later sign-outs with `JwtError::RevocationStoreCapacity`. Rows that `revoke_subject_before` raised above session version 1 are kept. The SQLite schema is unchanged.
