### Changed

- **`RaspSecurityLayer` reads a body once for all its signatures** instead of
  once per signature, and inspects a body over 64 KiB on Tokio's blocking pool
  instead of the async worker, at most one per available CPU at once (at least
  two); further ones wait without a time limit. The signatures and verdicts
  are unchanged. In a release build on one workstation a 1 MB JSON body
  without a match took about 8 ms instead of 100 to 150 ms.
