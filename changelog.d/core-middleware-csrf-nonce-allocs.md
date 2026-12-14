### Changed
- `rullst-core`: eliminate per-request heap allocations in `mask_csrf_token`, `csrf_proof_matches`, `csrf_token_from_cookies`, `MachineEndpointPolicy` pre-check, and `CspNonce` inline base64 storage without weakening security checks or changing public APIs.
- `cargo-rullst`: list the shared `Extension<Arc<SecurityConfig>>` behavior change under `cargo rullst upgrade` for `[app] behavior = "13.1"`.
