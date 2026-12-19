# AI provider capability matrix

This matrix describes the transport paths implemented by the current
`rullst-ai` source. Anthropic and Gemini streaming (with its explicit
cancellation) and token usage were added in v13; the v12 crate does not have
them. The matrix is not a claim that every model sold by a
provider accepts every request. Model availability, account entitlements,
regions, quotas, and upstream API behavior remain provider concerns.

Applications can inspect the same contract in code through
`AiProvider::capabilities()` or `AiClient::capabilities()`. Built-in provider
tests assert every row so unsupported paths remain explicit instead of silently
falling back to another operation.

| Provider transport | Text | Chat | Embeddings | Vision | JSON | JSON Schema | Streaming | Provider tools | Rullst timeout | Automatic retry | Explicit cancellation |
| --- | :---: | :---: | :---: | :---: | --- | :---: | :---: | :---: | :---: | :---: | :---: |
| OpenAI | yes | yes | yes | yes | native mode | yes | no | no | yes | no | no |
| Anthropic | yes | yes | no | yes | prompt only | no | native SSE | no | yes | no | yes (stream) |
| Gemini | yes | yes | yes | yes | native mode | yes | native SSE | no | yes | no | yes (stream) |
| DeepSeek (compatible preset) | yes | yes | no | no | native mode | documented models | SSE | no | yes | no | yes (stream) |
| Ollama (compatible preset) | yes | yes | yes | yes | native mode | yes | SSE | no | yes | no | yes (stream) |
| OpenAI-compatible | yes | yes | declared | declared | declared native mode | declared | declared SSE | no | yes | no | declared for SSE |

`yes` means Rullst constructs and parses that provider request. A configured
model can still reject vision, embeddings, or schema output. In particular:

- DeepSeek and Ollama are presets of the OpenAI-compatible adapter
  (`OpenAiCompatibleProvider::deepseek` and `::ollama`) that declare the rows
  above. DeepSeek JSON Schema goes to DeepSeek's `/responses` (its Chat
  Completions accepts no `json_schema` format) and is enabled for the models
  DeepSeek documents there: `deepseek-flash` (the default) and
  `deepseek-v4-pro`, plus the older name `deepseek-v4-flash`. Selecting another model makes the capability false and
  returns `UnsupportedCapability`, including in deterministic offline mode.
- Ollama vision, embeddings, JSON, and schema support depend on the installed
  local models. The preset sends those request shapes to Ollama's `/v1` API;
  it cannot prove that an arbitrary model implements them. Ollama's
  OpenAI-compatible API accepts JPEG, PNG and WebP images.
- Anthropic JSON uses an instruction requesting one JSON value. It is labelled
  `prompt only` because the current transport does not request native JSON mode
  or schema enforcement.
- Empty and `mock_*` credentials select deterministic offline behavior. They do
  not contact the configured endpoint and do not promote capabilities that the
  transport marks unsupported.
- The OpenAI-compatible adapter defaults to text/chat only. Its exact
  endpoint/model configuration must explicitly declare embeddings, vision,
  native JSON mode, JSON Schema, and SSE streaming. This reports which request shapes Rullst
  will send; it does not discover or certify model behavior.

## Live validation

Two transports have been used with real accounts: **Gemini**, by a
production application of the maintainer (no automated test runs against a
live account), and the **OpenAI-compatible** adapter, validated with Groq. Groq
is an OpenAI-compatible provider, so this says nothing about OpenAI's own API.
The OpenAI and Anthropic transports and the DeepSeek and Ollama presets are
tested offline only. Rullst's own tests stay offline in every case, and a live
use is evidence for the requests that application sends, not for every column
of its row.

## Vision input sources

The Vision column describes provider request-shape support, not unrestricted
image acquisition. `AiClient::prompt_with_image` accepts application-admitted
bytes. `prompt_with_image_file` additionally requires an exact canonical
`LocalImagePolicy` root and byte budget. `prompt_with_image_url` accepts only an
explicit `EgressFetcher`, so HTTPS host allowlisting, DNS pinning, peer and
redirect validation, proxy bypass, timeout and streaming limits are mandatory.
Both helpers verify bounded JPEG/PNG/WebP/GIF signatures; a supplied remote
media type must match the bytes. Capability and prompt checks happen before
file or network I/O. Local-directory trust, tenant/owner authorization, image
decoding safety and model behavior remain application/provider boundaries.

## OpenAI-compatible local and cloud endpoints

`OpenAiCompatibleProvider::try_local` accepts an unauthenticated OpenAI-shaped
base URL only when its host is a literal loopback IP such as `127.0.0.1` or
`::1`. It may use HTTP for local development and never probes localhost
implicitly; requiring an IP literal avoids trusting host-name resolution.
`try_local_with_bearer` supports an explicitly authenticated loopback server.
`try_cloud` requires HTTPS and Bearer authentication; empty and `mock_*` keys
select the offline fixture. All constructors reject URL credentials, query
strings, and fragments, disable redirects and environment proxies, cap images
at 10 MiB and JSON responses at 2 MiB, and retain the ordinary 30-second
configurable request deadline (for a stream, see
[Timeouts and cancellation](#timeouts-and-cancellation)).

This adapter covers `/chat/completions`, optional `/embeddings`, OpenAI-shaped
image content, the declared response-format modes, and opt-in strict
`text/event-stream` chat deltas. It does not claim Azure query/header
conventions, arbitrary authentication schemes, provider-native tools, retries,
automatic model discovery, or compatibility with an
unrelated HTTP protocol. Implement `AiProvider` for those explicit semantics.
Local runtimes such as llama.cpp server, LocalAI, LM Studio, and vLLM are
possible consumers only when their installed configuration exposes these exact
shapes; Rullst does not certify a product name or infer capabilities from it.

## Operational boundaries

### Streaming

`StreamingAiClient<P>` applies provider-independent output limits through
static dispatch. For an exact OpenAI-compatible configuration that declares
`with_streaming()`, Rullst parses incremental UTF-8 SSE deltas, requires the
terminal `[DONE]` marker, rejects an incorrect media type, malformed/truncated
events, a `finish_reason` of `length` or `content_filter` (the reply was cut
short or withheld) and all configured byte/chunk overflows. The maximums are 65,536 chunks
(4,096 before 13.1), 64 KiB per chunk and 2 MiB of delivered text.
The streaming transports read at most 64 MiB of raw response (2 MiB before
13.1), which is 1 KiB for each of the 65,536 chunks. Compatible servers send
about one token per chunk and repeat 220 to 340 bytes of `id`, `model`,
`created` and other fields in every event (Anthropic about 115 bytes, Gemini
about 300), so 2 MiB ended a compatible stream after about 6,000 to 9,000
events; a reply at both the chunk and the output limit is about 23 MiB on the
wire in the largest of these shapes. The figures come from the providers'
documented event formats, not from live calls. With smaller `StreamLimits`
the raw limit is 1 KiB for each chunk they allow plus the text they allow,
and never below 2 MiB. Only the pending event, at most 128 KiB, is buffered;
non-streaming responses keep their 2 MiB limit.

Anthropic and Gemini implement their native SSE protocols (v13) with the same
bounds, guardrails and cancellation. Anthropic reads `message_start`,
`content_block_delta` text deltas, `message_delta` and `message_stop`, ignores
`ping` and unknown event types, maps an `error` event to its error type only,
and requires `message_stop`. Gemini uses `streamGenerateContent?alt=sse`,
skips thought parts, maps an `error` object or `promptFeedback.blockReason` to
an error and requires a final `finishReason`. A truncated or withheld reply
(Anthropic `max_tokens`, `model_context_window_exceeded` or `refusal`; Gemini
`MAX_TOKENS` or a safety/recitation/blocklist reason) fails instead of being
returned as complete, in both the streaming and the non-streaming paths.

Since 13.1 the Anthropic and OpenAI-compatible providers (with the DeepSeek
and Ollama presets) can return a reply cut at the output token limit instead:
`with_truncated_replies()` opts in, and `chat_with_usage` (or
`ChatBuilder::send_with_usage`) then returns the partial text in a
`ChatCompletion` whose `is_truncated()` is `true`, with the usage the provider
reported. Only the output token limit qualifies (Anthropic `stop_reason`
`max_tokens`, compatible `finish_reason` `length`); a context-window, refusal
or content-filter stop stays an error. The methods that return plain text
(`prompt`, `chat`, `prompt_json`, `prompt_with_image`, `structured_output`)
cannot carry the mark and keep failing, as does a stream. Without the opt-in
(the default) nothing changes from 13.0. In offline mock mode an opted-in
provider cuts its reply to as many words as the output token limit
(`with_max_tokens`; Anthropic's default is 16,000) and marks it truncated, so
the partial-reply path can be tested without credentials. A custom provider
marks its own answer with `ChatCompletion::with_truncated(true)`.
The DeepSeek and Ollama presets stream through the OpenAI-compatible adapter
and request the final usage chunk.

### Token usage (v13)

| Provider transport | Fields read | Streamed usage |
| --- | --- | --- |
| OpenAI | `usage.prompt_tokens`, `completion_tokens`, `total_tokens`, `prompt_tokens_details.cached_tokens` | through the OpenAI-compatible adapter with `with_stream_usage()` |
| DeepSeek (compatible preset) | as OpenAI, with `prompt_cache_hit_tokens` | as OpenAI |
| Anthropic | `usage.input_tokens` + cache creation/read input tokens, `output_tokens` | `message_start` usage updated by cumulative `message_delta` usage |
| Gemini | `usageMetadata.promptTokenCount`, `candidatesTokenCount` + `thoughtsTokenCount`, `totalTokenCount`, `cachedContentTokenCount` | the latest `usageMetadata` of the stream |
| Ollama (compatible preset) | as OpenAI (`/v1` reports `usage`) | as OpenAI |
| OpenAI-compatible | `usage` when the server sends it | final usage chunk when the server sends one; requested only with `with_stream_usage()` |

Counts come only from these fields. A response without them reports `None`;
Rullst never estimates tokens or prices them.

### Timeouts and cancellation

Every built-in live transport applies a 30-second request deadline by default.
Each provider exposes `with_request_timeout(Duration)` to select a stricter or
longer deadline, and a loopback regression proves timeout classification on the
OpenAI-compatible transport. This bounds the local request future; it is not
proof that an upstream provider stopped work or billing.

Since 13.1 the deadline bounds a non-streaming request from start to end but
not a stream, which can stay healthy for minutes. The Anthropic, Gemini and
OpenAI-compatible streams use three bounds:

| Bound | What it limits | Default | Setting |
| --- | --- | --- | --- |
| Request timeout | From sending the request until the response headers arrive | 30 seconds | `with_request_timeout` |
| Stream idle timeout | Each read of the body, the first one included | the request timeout | `with_stream_idle_timeout` |
| Stream total timeout | From sending the request until the reply ends | 10 minutes, or the request timeout when that is longer | `with_stream_total_timeout` |

Passing any of them is `AiError::RequestError` with `is_timeout()`, whose
text names the bound, also after part of the reply reached the sink. Loopback
fixtures for each of the three streams cover a stream that outlives the
request timeout and completes, headers followed by silence, missing headers
and a slow drip that passes the total timeout. The adapters still do
not expose cancellation for ordinary `AiProvider` calls. `AiCancellation`
provides an explicit cloneable signal for `StreamingAiClient`; the compatible
transport and the Anthropic and Gemini streams race it against both the initial
request and every streamed body read. Other provider protocols still use
deadline/drop semantics.

### Retries

The adapters make one transport attempt. There is no automatic retry,
backoff, idempotency classification, or retry budget in `rullst-ai`. An
application-level retry must classify operations carefully and must not assume
that an interrupted provider request was never processed.

These provider-call rules are distinct from `AuditDeliveryClient`. The latter
supports one to five bounded attempts only for transport/deadline failures,
HTTP 429 and HTTP 5xx, while preserving a caller-supplied event ID. Its receiver
must deduplicate that ID because a timed-out request may already have been
accepted.

### Authenticated audit export

`AuditDeliveryClient` is an opt-in transport for application-minimized audit
events, not an AI provider adapter. It signs the exact JSON body with
HMAC-SHA256 plus a key ID and timestamp, caps an event at 16 KiB and an
acknowledgement at 8 KiB, disables redirects and ambient proxies, and requires
the acknowledgement to bind the original event ID. Cloud endpoints require
HTTPS; literal-loopback HTTP(S) is reserved for development fixtures. Empty or
`mock_*` keys never use the network.

The receiver owns signature/freshness verification, event-ID deduplication,
authorization, persistence, retention, key distribution/rotation and SIEM
operations. The client does not automatically attach itself to RAG/tools or
provider calls and does not inspect an arbitrary serialized event for secrets.

### Adaptive evaluation

`AdaptiveAiEvaluator<P>` is also independent of the provider capability table.
It wraps the configured text path with mandatory input guards, at most 32
strategy-directed turns, per-turn prompt/response/deadline limits and explicit
cancellation. Strategies classify each bounded response or low-cardinality
guardrail/provider/deadline outcome as passed, failed, inconclusive or another
prompt. Reports are versioned JSON and retain no raw prompt, response or
provider error.

The caller supplies the exact suite and provider/model/configuration subject
labels. Rullst neither discovers nor attests that identity. Repository tests
prove deterministic orchestration and redaction, not a live provider's safety;
operators must execute and review their versioned corpora against every exact
model they deploy.

### Tools

`ToolRegistry` is a separate [guarded local execution
boundary](ai-tool-security.md). Dispatch requires an exact policy allowlist,
principal authorization, closed JSON validation, payload limits, a call budget
and an audit sink. Destructive and financial calls additionally consume a
one-use approval bound to the exact payload. Applications may select either the
bounded process-local in-memory sink or `DurableToolAuditTrail`, whose local
versioned file validates restart integrity and fails closed on quota,
corruption, symlink targets and competing-writer growth. The durable sink is
single-process and does not provide authenticity, rotation, retention, backup,
external delivery or principal/approver authentication.

The registry is not connected to any built-in provider transport. Consequently
the provider tools column remains `no`, and local guarded execution must not be
advertised as provider-native function calling or an autonomous safe agent.

## Portable custom-provider default

A custom `AiProvider` receives a compatibility default of text, chat,
embeddings, and prompt-only JSON because those first three methods are required
by the trait and JSON has a guarded prompt fallback. Custom implementations
that deliberately reject one of those methods, or implement additional native
paths, must override `capabilities()`.

`FallbackProvider` reports the union of its configured providers. The union
means that at least one provider claims a path; it does not guarantee which
provider will satisfy a particular model-specific request. Text, chat, vision
and JSON requests try the next provider after any failure. Embeddings do not:
vectors from different models are not comparable, so `embed` uses the first
provider that supports embeddings and returns its error, skipping only
providers that report `UnsupportedCapability`.
