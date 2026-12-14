### Changed

- Supply-chain verification (`deny.toml` `yanked = "deny"` and root `Cargo.lock` `cargo audit --deny yanked`) now fails before merge when any dependency in root `Cargo.lock` is yanked (`ecdsa` updated to `0.17.1`, `serde`/`serde_core`/`serde_derive` updated to `1.0.230`).
- `Packaged distribution and installed CLI` now runs automatically on ready `chore/v*-release-*` and `packaged-distribution`-labeled pull requests before release branches merge to `main`.
- Fuzz evidence input tracking now normalizes same-`X.Y.Z` internal workspace prerelease suffixes (`-(alpha|beta|rc).N`) across root `Cargo.toml`, workspace crate manifests, and `*/fuzz/Cargo.lock`, failing closed on any source, external dependency, or formatting change.
