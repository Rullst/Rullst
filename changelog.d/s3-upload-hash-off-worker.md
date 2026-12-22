### Changed

- `rullst-core`: an S3 or R2 upload of more than 64 KiB from memory
  (`Storage::put` and a part of `MultipartUpload`) now computes its SigV4
  payload hash on Tokio's blocking pool instead of the worker thread that
  also serves requests, and hashes the copy it sends, so a 16 MiB object no
  longer holds a worker for about 8 ms or more. Signatures are unchanged.
