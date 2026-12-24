# Private course videos with Bunny Stream

`rullst-media` is an optional v13 package, first published in the
13.0.0-alpha.1 prerelease. It implements a bounded
private-video lifecycle: authorized creation and resumable upload, processing
refresh, explicit publication, current-entitlement playback, withdrawal, metadata
updates, deletion and durable reconciliation. Its standalone package is in the
v13 release inventory; it is not part of the framework facade. Existing starters are not
changed. Its [maturity tier](maturity.md) has been Extension since
13.0.0-alpha.5. The `s3` adapter [below](#s3-compatible-object-storage-s3-r2-minio)
has the same tier and is tested offline only.

The [crate integration guide](../../rullst-media/README.md) describes installation
(`rullst-media = { version = "=13.1.0-rc.2", features = ["bunny", "sqlite"] }`),
separate provider keys, required embed/CDN/direct-file
protection, HTTP security composition, browser uploads, captions/transcripts,
typed failure handling, SQLite retention and backup responsibilities.

Since 13.0.0-alpha.5 an application that only creates and uploads videos can
configure Bunny with the library API key alone
(`BunnyCredentials::upload_only` and `BunnyConfig::upload_only`; playback and
webhook verification then return `Unsupported`), list the provider library page
by page with `VideoProvider::list` (search, title or date order, duration,
processing state, upload time and thumbnail), create a video with its real title
in one call with `create_with_metadata`, and raise the browser upload limit above
1 GiB, up to 64 GiB, with configurable `video/*` types. The
[crate guide](../../rullst-media/README.md)
gives the details.

Run `cargo run -p rullst-media --example private_course_video --all-features`
to exercise the executable offline journey. Empty or `mock_*` credentials never
become live playback authority; production store configuration rejects them.
Applications supply authenticated tenant/course membership and current entitlement.

Automated acceptance uses actual local HTTP, SQLite and Chromium with controlled
media. It checks signatures, upload bytes and failure recovery, CSRF and tenant
denial, media decoding, captions/keyboard interaction, withdrawal and deletion.
A production application of the maintainer uses the Bunny adapter with a real Bunny
Stream library (create, browser upload, status, update, deletion and private playback);
no automated test runs against a live account, and transcoding, CDN and iframe edge
cases are not covered by Rullst's own tests. The manual check below passed
against a real test library on 21 December 2026 (see
[Validating against a real account](#validating-against-a-real-account)). Signed URLs do not imply
DRM, immediate revocation of existing capabilities or prevention of all copying.

See the [managed-video acceptance roadmap](managed-video-roadmap.md) and the
[specification](spec.md#v13-managed-video-implementation-boundary). Release
acceptance remains separate from implementation and local test success.

## Operation timeout

Each public `MediaService` operation has a total deadline: 20 seconds unless
the application sets another with `MediaService::with_operation_timeout`
(13.1), from 5 to 120 seconds. Any other value returns
`MediaError::OperationTimeoutOutOfRange` when the service is built.

```rust,ignore
let media = MediaService::new(provider, store)?
    .with_operation_timeout(std::time::Duration::from_secs(45))?;
```

The deadline covers the host's authorization checks, the local SQLite
transactions and every provider request of one call. It does not cover upload
bodies: the browser sends them to Bunny Stream (or to S3 with a presigned
`PUT`) with an upload grant, never through the server. For Bunny Stream a
metadata update is a read, a write and a verifying read, and a create is
followed by the metadata update of the new video, so one call can make up to
four provider requests. Each request stays limited by the adapter, whatever
the operation timeout: 8 seconds per request (3 to connect), and 12 seconds
for a read and its single retry. With these limits a Bunny Stream create can
use about 40 seconds of provider time, so the default 20 seconds can end a
slow metadata update first; raise the timeout when a library's API is slow.
The range has these reasons:

- 5 seconds is the shortest: one SQLite lock or connection wait lasts up to 5
  seconds before it returns `Busy`, and a shorter deadline would turn that
  retryable answer into `Uncertain`.
- 120 seconds is the longest: the adapters' own request limits already end the
  slowest operation before it, so a longer deadline would bound nothing and
  only keep an interrupted intent leased for longer.

When the deadline passes, the call returns `MediaError::Uncertain` and its
intent stays journaled; `reconcile` (or the next management call) drives it
after its lease. The lease lasts 45 seconds, or the operation timeout plus 25
seconds when that is longer, so a second caller cannot claim an intent while
the call that holds it may still be working on it.

## Validating against a real account

No automated test runs against a live Bunny Stream account. The
`bunny_live_check` example is a manual check that the maintainer, or anyone
with a Bunny Stream account, runs once against a **dedicated test library**.
CI and `cargo test` only compile it, and it refuses to start without its
environment variables:

| Variable | Value |
| --- | --- |
| `RULLST_BUNNY_LIVE_TEST` | `1`; required, against an accidental run |
| `RULLST_BUNNY_MODE` | `full` (complete credentials, playback checks) or `upload-only` (API key only) |
| `RULLST_BUNNY_LIBRARY_ID` | numeric id of the test library |
| `RULLST_BUNNY_API_KEY` | the library's API key |
| `RULLST_BUNNY_READ_ONLY_KEY` | `full` only: the library's read-only API key (webhook verification) |
| `RULLST_BUNNY_EMBED_TOKEN_KEY` | `full` only: the embed view token authentication key |
| `RULLST_BUNNY_CDN_TOKEN_KEY` | `full` only: the pull zone's token authentication key |
| `RULLST_BUNNY_CDN_HOST` | `full` only: the pull zone host, `<zone>.b-cdn.net` |
| `RULLST_BUNNY_OPERATION_TIMEOUT_SECS` | optional, 5 to 120 (default 20) |
| `RULLST_BUNNY_PROCESSING_DEADLINE_SECS` | optional, 60 to 3600 (default 900) |
| `RULLST_BUNNY_LIVE_VIDEO` | optional: a clip (`.mp4`, `.webm` or `.mov`, at most 50 MiB) to upload instead of one generated with `ffmpeg` |

With `full`, embed and CDN token authentication must be enabled on the test
library and its pull zone. Then run:

```sh
cargo run -p rullst-media --features bunny,sqlite --example bunny_live_check > report.md
```

The check lists the first library page, creates one video through
`MediaService`, uploads a 3-second clip that `ffmpeg` generates (FFmpeg's
synthetic test pattern; no video file is in the repository) with the same TUS
requests and headers as `BUNNY_UPLOAD_MODULE`, refreshes until processing ends,
publishes the video, and fetches signed embed, HLS and (when the library has the
MP4 fallback) MP4 URLs, each of which must open, while the same URL with one
token character changed and without its token must be refused. Upload-only
credentials must refuse playback with `Unsupported` instead. It then holds one
metadata update back for 3 seconds longer than the operation timeout, which
must end the call with `Uncertain` before the update is sent, and, after the
interrupted call's lease, lets a service with a longer timeout finish the same
update. Last, it deletes the video and reads it back to confirm that it is
gone. When an earlier step fails, it still deletes the video directly at Bunny,
and it prints the video's id to stderr when the video is created, so a
leftover can be deleted by hand. Notifications (webhooks) are not exercised:
they need a public endpoint. Bunny's player answers a refused embed with HTTP
200 and an error page whose title is the status; the check counts that page as
the status in its title.

Values are never printed; only whether each variable is set. stdout receives a
Markdown report (date, crate version, the result, time and HTTP status or
typed error of each step, and what was not exercised) without keys, URLs,
library or video ids. The exit status is 0 when every step passed, 1 when one
failed and 2 when the check refused to start, before creating anything.

### What was validated

On 21 December 2026 the maintainer's test library passed the check with
13.1.0-rc.1 code in both modes:

- `full`: library listing, create, TUS upload, processing, publish; signed
  embed and HLS URLs opened, and the same URLs with one token character changed
  or without the token were refused (embed and CDN token authentication on); a
  metadata update held past the 20-second timeout ended with `Uncertain`, and
  the same update finished with a 43-second timeout after the lease; delete and
  read-back.
- `upload-only`: the same lifecycle steps, and the playback grant was refused
  with `Unsupported`.

Not validated live: the MP4 fallback (off in that library), notifications
(webhooks), resuming an interrupted upload, uploads of more than one 1 MiB
chunk, DRM and CDN caching.

## S3-compatible object storage (S3, R2, MinIO)

**Status: Extension, tested offline only.** Its tests run against the offline
mock and a loopback HTTP fixture that checks the shape of the SigV4
`Authorization` header and the payload digest without recomputing the
signature. No automated test runs against a live AWS S3, Cloudflare R2 or MinIO
service, so provider interoperability is not yet validated. The opt-in `s3` feature adds
`rullst_media::s3::S3Storage`, a second `VideoProvider` beside Bunny Stream for
AWS S3, Cloudflare R2 and MinIO (custom endpoint). It stores and serves the
uploaded original. There is **no transcoding**, HLS or renditions: browsers play
the file that was uploaded, so upload a format they can decode (for example
H.264/AAC MP4).

| Step | Mechanism |
| --- | --- |
| Create | The adapter derives the video id from the local creation marker and writes a small private `metadata.json` beside the object. Writing it again with the same marker writes the same object, so the adapter declares `create_is_idempotent()`, and a create that failed transiently (a timeout, `503 SlowDown`, an R2 `429`) is sent again by the next `reconcile`, `retry_failed` or management call after its lease (45 seconds with the default [operation timeout](#operation-timeout)) instead of stopping as `CreationUnconfirmed` (13.1). |
| Upload | `MediaService::upload_declared` checks the host's `Authorization`, then signs a presigned `PUT` for `{prefix}{video}/original`. The signature binds the declared `Content-Type` and exact `Content-Length`; types outside `with_content_types` and sizes above `with_max_object_bytes` are refused before signing. |
| Confirm | `refresh` or `publish` sends `HEAD`; a non-empty object within `with_max_object_bytes` whose type is accepted becomes `Ready`, anything else `Failed` (a new grant may then replace it). |
| Playback | `playback(..., PlaybackKind::Original)` returns a presigned `GET` after the usual entitlement and publication checks. `Range` requests go directly to the bucket. |
| Delete | `delete` removes the original and its metadata object. |

Object keys are always generated by the server: an optional validated prefix
plus the adapter's UUID-shaped id; no request value becomes a path. Upload and
playback grants expire after at most 900 seconds (`s3::MAX_GRANT_SECONDS`) and
never after the host's permission. Signed URLs live only in the private
`UploadGrant` signature and `PlaybackGrant::expose_url`; `Debug` output and
`MediaError` never contain them, and signing runs with tracing disabled. Never
log the grant JSON you send to the browser.

```rust,ignore
use rullst_media::{LibraryId, UploadDeclaration, s3::{S3Config, S3Credentials, S3Storage}};

// AWS_ACCESS_KEY_ID / AWS_SECRET_ACCESS_KEY (+ optional AWS_SESSION_TOKEN).
// Pass `project_environment()?.requires_secure_defaults()` (13.1+) so staging
// and production fail closed on unset or empty keys while explicit `mock_*`
// values select the offline mock (which `StoreConfig::production` still rejects);
// `S3Credentials::from_env()` keeps the 13.0 offline fallback in every environment.
let credentials = S3Credentials::from_env_with_secure_defaults(true)?;
// Cloudflare R2: https://<account>.r2.cloudflarestorage.com, region `auto`.
let config = S3Config::r2(LibraryId::new(1)?, "<account-id>", "course-videos", credentials)?
    .with_key_prefix("lessons/")?
    .with_content_types(["video/mp4", "video/webm"])?
    .with_max_object_bytes(2 * 1024 * 1024 * 1024)?;
// AWS S3: S3Config::aws(library, "eu-west-1", "course-videos", credentials)
// MinIO:  S3Config::custom(library, "https://minio.example.internal:9000", "us-east-1", "course-videos", credentials)
//         (path style; HTTPS required except for a literal loopback address)
let provider = S3Storage::new(config)?;

// In the CSRF-protected upload-grant route, after validating the browser's file:
let declared = UploadDeclaration::new(file_type, file_size)?;
let grant = media.upload_declared(&policy, &actor, &scope, &lesson, 600, &declared).await?;
```

The browser then sends exactly one request:

```js
// grant.protocol === "PresignedPut"
await fetch(`${grant.endpoint}?${grant.signature}`, {
  method: 'PUT',
  headers: { 'Content-Type': grant.content_type },
  body: file, // its size must equal grant.content_length
});
```

Bucket CORS must allow the application origin to `PUT` with a `Content-Type`
header and to `GET`/`HEAD` with `Range`. Keep the bucket private: no public
access, no public `r2.dev` URL and no custom-domain public access. Credentials
need `GetObject`, `PutObject` and `DeleteObject` on the prefix and `ListBucket`
(so that `HEAD` on a missing object returns 404 instead of 403). An AWS S3 CORS
configuration (R2 accepts the same rules as JSON in its dashboard or API):

```json
[
  {
    "AllowedOrigins": ["https://app.example.com"],
    "AllowedMethods": ["PUT", "GET", "HEAD"],
    "AllowedHeaders": ["content-type", "range"],
    "ExposeHeaders": ["ETag", "Content-Length", "Content-Range", "Accept-Ranges"],
    "MaxAgeSeconds": 600
  }
]
```

Limits: one `PUT` uploads at most 5 GiB and is not resumable; there is no
multipart upload, malware scanning, transcoding or thumbnailing. Whether a
provider enforces the signed `Content-Length` and `Content-Type` is part of the
unvalidated interoperability; the `HEAD` check after upload is the enforced
bound. A presigned URL is a bearer capability until it expires, even after
withdrawal or deletion. Provider event notifications are not consumed;
confirmation is explicit through `refresh` or `publish`.
