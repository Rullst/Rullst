# Rullst AI

> **Vision preserved:** capability-typed schema support, local-model boundaries,
> and autonomous-agent ideas remain itemized with an implementation opinion in the
> [capability ledger](../capability-ledger.md#ai-and-mail).

`rullst-ai` is a provider-agnostic LLM client with mandatory outbound prompt-injection checks,
PII masking, deterministic offline fixtures, JSON mode, explicit JSON Schema output, and a bounded
tenant-aware RAG pipeline.

## Provider capabilities

| Provider | Chat | Vision | Embeddings | JSON mode | Native JSON Schema |
|---|---:|---:|---:|---:|---:|
| OpenAI | yes | yes | yes | yes | yes |
| Gemini | yes | yes | yes | yes | yes |
| Anthropic | yes | yes | no | prompt-constrained | no |
| DeepSeek (compatible preset) | yes | no | no | yes | `deepseek-flash`, `deepseek-v4-pro` (and the older `deepseek-v4-flash`) |
| Ollama (compatible preset) | yes | model-dependent | yes | yes | model-dependent |
| OpenAI-compatible local/cloud | yes | declared | declared | declared | declared |

Unsupported capabilities return `AiError::UnsupportedCapability`; the client does not silently
switch to an unrelated endpoint or represent a fixture as a live-provider result.

Anthropic requests allow up to 16,000 output tokens unless `AnthropicProvider::with_max_tokens`
sets another limit (the Messages API requires one, and adaptive thinking counts toward it). A
non-streaming request must end within the request timeout (30 seconds by default), and a reply of
thousands of tokens can take longer than that to generate; stream long replies with
`StreamingAiClient`, whose body is bounded by the stream timeouts below, or raise
`with_request_timeout`. A reply the API reports as cut short (`stop_reason`
`max_tokens` or `model_context_window_exceeded`) or declined (`refusal`) returns
`AiError::ApiError` instead of the partial text. `OpenAiProvider` sends no output limit on text or
vision requests, so the model's own limit applies, and a reply whose `finish_reason` is `length` or
`content_filter` likewise returns `AiError::ApiError`. Since 13.1.0 `OpenAiCompatibleProvider` and its
DeepSeek and Ollama presets do the same on their non-streaming requests (13.0 returned the partial
text there), and DeepSeek's JSON Schema output through `/responses` fails when the response `status`
is `incomplete`.

`OpenAiCompatibleProvider` sends no output limit unless `with_max_tokens` (since 13.1.0) sets one,
so the server's own default applies. A limit set there is sent as `max_tokens` on every Chat
Completions request, streaming or not, and as `max_output_tokens` on DeepSeek's `/responses`; raise
it when replies fail at the limit.

`OpenAiCompatibleProvider` covers servers implementing the named OpenAI
`/chat/completions` and optional `/embeddings` shapes. It defaults to chat-only;
vision, embeddings, JSON mode, and JSON Schema must be declared for the exact
endpoint/model pair. `try_local` permits unauthenticated HTTP only on a literal
loopback IP, `try_local_with_bearer` adds explicit local authentication, and
`try_cloud` requires HTTPS plus a Bearer credential. The `ollama` preset does
not use these scopes: it accepts unauthenticated `http://` to any host, so
`OLLAMA_HOST=gpu.lan:11434` sends prompts and replies over the network
unencrypted; use a loopback address or an `https://` URL for it. All of these
disable redirects and environment proxies and bound response bodies. Different
protocols use a custom public `AiProvider`, not an arbitrary-HTTP mode.

Two presets configure it for a service and keep that service's name in errors:
`OpenAiCompatibleProvider::deepseek(api_key)` targets `https://api.deepseek.com`
with `deepseek-flash` (`try_with_model` selects another model) and declares
chat, JSON mode and streaming with usage; its JSON Schema output goes to
DeepSeek's `/responses`, because DeepSeek's Chat Completions accepts no
`json_schema` response format, and its JSON mode adds a system instruction,
because DeepSeek requires the word "json" in the prompt.
`OpenAiCompatibleProvider::ollama(host, model)` targets the server's `/v1` API
without a credential (plain HTTP is accepted for any host, since nothing
secret is sent) and declares chat, streaming with usage, JSON mode, JSON
Schema, image input and embeddings (`nomic-embed-text` by default). Until
13.0.0-alpha.4 these were the separate `DeepSeekProvider` and `OllamaProvider`;
Ollama then used its native `/api/chat` and `/api/embed`.

### Default models and provider errors

`GeminiProvider::new` generates with `gemini-3.5-flash-lite`, Google's current
Flash-Lite model (13.0.0-alpha.4 and earlier used `gemini-2.5-flash-lite`, from
the 2.5 line that new AI Studio keys could not use), and embeds with
`gemini-embedding-001`, which Google lists until May 14, 2028. The embedding
default is kept on purpose: another embedding model produces vectors in a
different space, so changing it would make stored embeddings incomparable with
new ones. Re-embed stored vectors before calling `with_embedding_model`.
Defaults follow provider retirements, so pin the model your account supports
with `with_model`.

When a provider answers with an HTTP error, every provider and streaming
transport returns `AiError::HttpStatus(AiHttpError)` (since 13.0.0-alpha.5;
earlier releases returned `AiError::ApiError`). `status()` is the code as a
number, `retry_after()` the `Retry-After` header in seconds (or the
`retryDelay` of Gemini's `RetryInfo`), and `code()` and `message()` the
provider's own error code and message when the body is JSON that carries one.
At most 16 KiB of the body is read; the message is one line of at most 300
characters, with URL queries, URL credentials, `key=`/`token=` values and
key-shaped tokens redacted, and HTML or plain-text bodies add nothing. The
text is `<Provider> returned HTTP <status>`, followed by `: ` and the code and
message, for example `Gemini returned HTTP 429 Too Many Requests:
RESOURCE_EXHAUSTED: You exceeded your current quota…`. The message is the
provider's wording for logs and operators, not a message for end users.

```rust,no_run
use rullst_ai::{AiError, AiProvider, providers::gemini::GeminiProvider};

async fn draft(provider: &GeminiProvider) -> Result<String, String> {
    match provider.prompt("Draft a lesson outline").await {
        Ok(text) => Ok(text),
        Err(AiError::HttpStatus(error)) if error.status() == 429 => Err(match error.retry_after() {
            Some(delay) => format!("The AI quota is used up; try again in {} s.", delay.as_secs()),
            None => "The AI quota is used up; try again later.".to_string(),
        }),
        Err(AiError::HttpStatus(error)) if error.status() == 404 => {
            Err("The configured AI model is not available.".to_string())
        }
        Err(other) => Err(other.to_string()),
    }
}
```

Transport failures are `AiError::RequestError(AiRequestError)` (`is_timeout()`,
`is_connect()`), and JSON failures `AiError::SerializationError(AiJsonError)`;
neither exposes the HTTP or JSON library's own type.

## Guarded client

```rust,no_run
use rullst_ai::{AiClient, AiError, providers::openai::OpenAiProvider};

async fn answer(api_key: String, user_text: &str) -> Result<String, AiError> {
    let client = AiClient::new(OpenAiProvider::new(api_key));
    client
        .chat()
        .system("Answer concisely.")
        .user(user_text)
        .send()
        .await
}
```

`AiClient::prompt`, chat, vision, embedding, JSON, and structured-output calls run the same
guardrail stage before provider dispatch. Built-in providers repeat the check on direct trait calls.
Call custom `AiProvider` implementations through `AiClient` when the application needs the same
mandatory boundary.

The current guardrail blocks deterministic injection patterns, provider delimiter tokens, external
image beacons and invisible Unicode controls with no ordinary use in text.

Image beacons are images a renderer or a browser could load from a remote address. Since 13.1.0
the text is parsed with a CommonMark parser, `pulldown-cmark`, as plain CommonMark, with the GFM
extensions and with every extension of that parser, and a second reader refuses any image whose
label or destination it cannot classify. Code is not exempt, so a text that quotes a remote image as
an example is refused. An image is refused when its label, or a label right after it, could name a
link reference definition with a remote destination: labels are compared by their ASCII letters and
digits, so `vec![a, b]` beside a citation list (`[1]: https://…`) passes and `vec![1]` beside it is
refused; a label with a non-ASCII character, a backslash, `&`, `%` or a bracket, or a definition
that does not open its line, could name any image. Text after an image is also judged as its destination or reference, whether or not the image has
its own local destination: a later `]` that closes no bracket opened after the image (brackets
paired with and without backslash escapes, and with and without code spans, `<…>` tags and `$…$`
hiding them), a label right after the image's own, and every `]` after the image in the same
paragraph, however the brackets between pair and whatever spans stand between. White space (with
the control characters U+0002, U+0003 and U+001C to U+001F), line breaks and block quote markers may come before the
destination or reference; in the same-paragraph reading the white space does not cross a blank line
and `>` counts only where it opens a line. An image inside a code span is not judged this last way
only when renderers pair that span alike: from the start of the text every backtick run has the
same length and pairs on its line, and no `[`, `<` or `\` stands outside the spans before it. The
image is refused when that destination is not certainly local or that label could name a remote
definition. So `[![logo](logo.png)](https://…)`, `[![logo]](https://…)`, `vec![x] (https://…)`,
`![logo](logo.png) and [site](https://…)` and Rust code such as
`use vec![x] and see [docs](https://…)` in one paragraph are refused, while the same image and link
in separate paragraphs, or with the code in a code span (`` `vec![x]` ``), pass. Some renderers
remove parts of the text before reading paragraphs, so since 13.1.0-rc.2 the bracket reader also
reads the text without each line that starts like a link reference definition (`[label]:`), with a
destination or title line after it and the blank lines after them, once more with those lines kept
and only the blank lines after them removed, and without the blank lines between the items of a list
holding a line that starts with `>` or a nested list, and after it; the definitions of the whole text still name the
labels. It also reads the text with the definition expressions of several renderers applied as they
are written, to the text in its written case: each definition holding a `!` both removed and kept
(a renderer keeps one whose label is not used), a title after blank lines left as a line of text,
the removal repeated until no definition is left, and definitions removed inside list items at any
indentation. One of those renderers sets `<code>` elements and HTML or fenced blocks aside before it
looks for definitions, so the text is read that way too where that makes a definition. A text for
which these readings cannot be made within their bounds is refused: more than three definitions
holding a `!` or following a block on its last line (every combination of them is read), a `<code>`
element holding the edge of a block in a text with definitions, a removal that would read the text
again too many times, or readings that together with the text hold more than 256 KiB. A text of
about 50 KiB or more that holds an image, a definition and a list with a quoted line can reach that
last bound without any remote image: 1 of 2,740 real Markdown files of up to 64 KiB did.
U+2424 counts as white space between an image's label and its target. All three image readers also read the text without its C0 control characters other than tab
and line feed, which some renderers delete before parsing. On the Markdown files and Rust sources
of 1,364 crates.io package versions, judging text after images this way refuses 24 of 48,714
Markdown sections (split at headings) and 4 of 64,708 rustdoc comment blocks that the guardrail
accepts without it; read as whole files, it refuses 356 of 5,500 sampled `.rs` files, 344 of them
generated `web-sys` bindings, whose inner attributes are followed without a blank line by
`#[doc = "[MDN Documentation](https://…)"]`. The readings without definitions, list ends and
control characters, and the definition expressions, refuse 3 of these Markdown sections more (one
changelog section, in three versions of a crate, whose nested list items hold fenced code with
`vec![…]`) and none of the other texts. Raw HTML is read too: the start tags of `img`,
`image`, `source`, `input`, `video` and `audio`, anywhere in the text (code and comments included),
with any quoting, case or line breaks and also when left open, are refused when a `name=value` pair
in them, also one inside another attribute's value, whose name ends in `src`, `srcset`, `href` or
`poster` holds a value with a `:` (a scheme, `data:` included) or a `//` or backslash authority, as
written or after HTML character references; percent-encoding is not decoded. The tags are also
looked for after decimal references and backslash escapes are decoded in the whole text, as one
renderer writes them. Some renderers write text from a Markdown construct, or from beside it, into
HTML attributes. So since 13.1.0-rc.2 an attribute that loads an address or runs a script is refused
where it stands near a construct: after the first `[` of a paragraph that holds an image, link,
reference or definition, after an address with a code span directly behind it, in braces, and on a
line that opens a code block, table or directive. These are `src`, `srcset`, `imagesrcset`,
`background`, `poster` and, in braces, `href` with a value that is not certainly local, a `style`
value with a function that can take an address, event handlers such as `onload`, `srcdoc`, and the
names that HTMX, Alpine.js, Vue and Angular read (`hx-`, `sse-`, `ws-`, `x-`, `v-`, `ng-`,
`data-hx-`, `data-ng-`, `@` and
`:` at the start of the name, and `_`). Code is text to a renderer that shows it as code, so these
attributes are not judged in a fenced block whose three or more backticks stand at the left margin,
outside an HTML block or a formula, with a language name or nothing else behind them, nor in a code
span on one line outside brackets, a link's target, braces and tags. A block that is indented, such as one in a
list item, or that names more than the language (`title="a.js"`), is judged as text, because some
renderers read it so; so is a code span after a backtick whose pair renderers may not agree on, such
as one in an address or one over a `|`. Where renderers may disagree about where a block starts or
ends, it is judged as text too. When the value of any attribute there could stay
open where the construct ends, one of these attributes anywhere in the text, code included, is
refused. An `image` tag that
holds a link or a web address is refused as well, because an SVG image loads the `href` of a link
written into it. Image and figure directives, and a construct one renderer writes as an embedded
frame, are refused with a source that is not certainly local. This also refuses ordinary text about
HTML next to a link, such as a sentence that names an event handler with its value without code
marks, and code outside such a block: 4 of 19,837 Markdown sections from npm packages, many with
JSX, none of 48,678 Markdown sections and 10,949 rustdoc comment blocks and 24 of 5,500 whole `.rs`
files from crates.io packages that the guardrail accepted before. A renderer that knows no code
fences, or ends one at an empty line, reads the text of a fenced block as Markdown, both attribute
lists and a quote that ends an attribute early in a label, target, title or definition; the guardrail
does not judge most of that text. Of the syntax a renderer reads only with an optional extension,
front matter, template comments and some formulas are not taken into account. Other elements (`script`,
`iframe`, `link`, `track`, `object`, `embed`) and `<meta>` refresh are not inspected, and CSS
`url()` and event handlers in tags the text itself holds only near a construct as above, so an
application that renders model replies as HTML must still sanitize them, and a renderer that departs
from CommonMark, GFM and the
HTML tokenizer can still differ from these readings. The HTML inspection has no setting to turn it off: an application that must pass text with remote image tags through the guardrail, for example an HTML e-mail relayed to a model, must strip or rewrite those tags before calling it.

Since 13.1.0-rc.2 the image readers read texts of at most 64 KiB (65,536 bytes, the most a reply
stored for replay holds), so the check's time stays bounded. A longer text that holds a `![` or one
of these tags in any reading is refused with `data_exfiltration` without its images being read; one
that holds neither is not refused for its length. The rule for attributes above reads a text of any
length. Under the bound the slowest text found, among 1,812
generated shapes of 64 KiB, takes about 0.15 s in a release build. A longer text costs more in
proportion: the slowest shape found takes less than 0.4 s per MiB. Both were measured on one laptop
and are no guarantee. On the same sources this refuses no Markdown
section or rustdoc comment block, and 46 of the 5,500 whole `.rs` files: those over 64 KiB that
hold `#![…]` or `vec![…]`. Send a longer context, such as retrieved passages, as several messages
of at most 64 KiB each, or remove its images first. `RagPipeline` builds one prompt: when it is over
64 KiB and a passage holds an image, the query ends with `ContextRejected` (see `RagConfig`).

Since 13.1.0 the async calls (the clients, the built-in providers, the fallback chain,
`StatefulChat`, `RagPipeline` and `AdaptiveAiEvaluator`) read text over 2 KiB on a thread of its own,
so a slow text does not hold up the other requests of an async worker. The messages of a request
count together. At most one text or request per available CPU is read at a time. Of those that wait,
a short text is read before a longer one that arrived shortly before it, and no text waits for one
that arrives more than ten seconds after it. These sizes and times are current values and can change.
The wait has no time limit, and each waiting call holds a copy of its text: limit the size and number of requests, and put a timeout around the call, when many clients can send
large texts. The verdicts do not change. `AiGuardrails::inspect` and `prepare` are synchronous and read on
the thread that calls them: in an async handler, run them in `tokio::task::spawn_blocking` for a
large text.

The invisible controls refused are zero-width spaces, bidirectional embeddings, overrides and
isolates, word joiners, fillers, Unicode tag characters and the variation selectors supplement. Soft
hyphens, bidirectional marks, emoji variation selectors and, since 13.1.0, the zero-width joiner and
non-joiner (emoji sequences, Persian, Indic scripts) are removed before phrase matching instead of
being blocked; the image checks read the text both with them removed and as written. Since 13.1.0 the tag characters of a flag emoji are accepted when they spell a listed
ISO 3166-2 subdivision code (England, Scotland, Wales, Texas and about 5,000 others), and one
ideographic variation selector is accepted directly after a CJK unified ideograph (a Japanese name
variant). Any number of the removed characters passes, and each accepted flag or variation sequence
carries a choice among the listed codes or the 240 selectors, so they can carry data a person does
not see. Check-digit-valid CPF/CNPJ numbers (canonical formatted or unformatted),
card-like digit runs and email usernames are masked before outbound transmission; alphanumeric CNPJs
and other identifiers are not recognized. This is a bounded heuristic control, not proof that
arbitrary input or model output is safe; authorization, tool permissions, output encoding, and
domain validation remain application responsibilities.

## Adaptive evaluation runner

`AdaptiveAiEvaluator<P>` runs application-defined multi-turn strategies over
static provider dispatch and the mandatory prompt guardrail. One scenario is
limited to 32 turns, 16 KiB per generated prompt and 2 MiB per response, with
an independent deadline and explicit cancellation. Each observation exposes a
bounded response only while the synchronous strategy chooses pass, fail,
inconclusive or its next prompt.

The versioned JSON report keeps the exact caller-supplied suite/subject labels,
provider name, status, terminal code and per-turn byte counts/outcomes. It does
not retain prompts, responses or provider error bodies and can itself be sent
through `AuditDeliveryClient`. The subject label is not automatic model
discovery, and the deterministic offline runner test is not live-model
evidence. Operators must version their scenario code/corpus and execute it
against each exact model/configuration they intend to approve; no passing suite
proves universal safety, groundedness or jailbreak resistance.

## Authenticated audit delivery

`AuditDeliveryClient` can export an application-minimized RAG, tool or provider
event to one exact endpoint. Cloud configuration requires HTTPS; local
development allows HTTP(S) only on a literal loopback IP. Each JSON envelope is
limited to 16 KiB and HMAC-SHA256 authenticates the exact bytes together with
the key ID and Unix-millisecond timestamp. A caller-generated event ID remains
stable across at most five attempts, and success requires a closed JSON
acknowledgement that repeats that ID. Cancellation covers request, response and
retry waits; empty or `mock_*` keys select a deterministic offline fixture.

Only transport/deadline failures, HTTP 429 and HTTP 5xx are retryable. Because
a timeout can happen after remote acceptance, the receiver must enforce
idempotency by event ID as well as signature/freshness validation. The client
does not minimize arbitrary serialized data, retain a durable outbox, rotate
keys, authorize operators or provide a SIEM receiver. Those remain explicit
application/deployment responsibilities.

## Token usage (v13)

`AiProvider::chat_with_usage`, `ChatBuilder::send_with_usage` and
`StreamSummary::usage()` expose the token counts a provider reports (input,
output, total and cached input) from its documented response fields. Absent
counts stay `None`; nothing is estimated or priced.

## Bounded streaming and cancellation

`StreamingAiClient<P>` is a static-dispatch extension for genuinely
incremental providers. The OpenAI-compatible adapter implements the strict SSE
path only when the exact endpoint/model configuration opts into
`with_streaming()`. It checks the prompt before I/O, requires
`text/event-stream` and `[DONE]`, bounds the raw response (64 MiB since 13.1,
2 MiB before), chunk count (65,536), each chunk (64 KiB) and aggregate output
(2 MiB), and rejects malformed or truncated events and a
`finish_reason` of `length` or `content_filter` with `AiError::ApiError`.

Anthropic and Gemini stream through their native SSE protocols (v13) with the
same bounds and cancellation; a truncated or withheld reply fails in both the
streaming and non-streaming paths.

`AiCancellation` is cloneable and aborts a supported request while it is
waiting for headers or another body chunk. That drops the local request future;
it cannot prove that an upstream server stopped work or billing. The other
built-in transports and ordinary non-streaming calls retain deadline/drop
semantics until their different wire protocols have equivalent tests.

### Stream timeouts (13.1)

A streamed reply is not bounded by the whole-request deadline, because a
healthy stream can last minutes. The Anthropic, Gemini and OpenAI-compatible
streams apply three bounds instead:

| Bound | What it limits | Default | Setting |
|---|---|---|---|
| Request timeout | From sending the request until the response headers arrive | 30 seconds | `with_request_timeout` |
| Stream idle timeout | Each read of the body, the first one included | the request timeout | `with_stream_idle_timeout` |
| Stream total timeout | From sending the request until the reply ends | 10 minutes, or the request timeout when that is longer | `with_stream_total_timeout` |

A stream that passes one of them fails with `AiError::RequestError` whose
`is_timeout()` is true and whose text names the bound, even after part of the
reply reached the sink. An error status whose body does not arrive within the
idle timeout is returned without the provider's message. Non-streaming
requests keep the request timeout from start to end.

Until 13.1 the request timeout bounded a whole stream, so a stream longer than
30 seconds failed by default. An application that set `with_request_timeout`
keeps that bound for the response headers and, unless it sets
`with_stream_idle_timeout`, for each read of the body, while the whole stream
may now run until the stream total timeout.

## Tenant-aware chat memory

`StatefulChat<M>` is a static-dispatch orchestration boundary over
`ChatMemory`. It binds every conversation to trusted `TenantContext`, loads a
bounded even history, calls the guarded client, and atomically appends the user
and assistant halves after successful generation. A new message or a response
that the guardrail refuses is rejected as
`StatefulChatError::Generation(AiError::BlockedByFirewall(_))`, and neither half
is stored: the application would render the response, and a remote image in it
would load there. `InMemoryChatMemory` is a bounded deterministic offline store.

The stored history passes the guardrail again on every turn, each message on its
own. An entry it refuses, such as one that an earlier version accepted and
stored, does not fail the turn: since 13.1.0-rc.2 the request carries
`[This earlier message is not available.]` with the same role in its place. The
refused text does not reach the provider and the stored row is unchanged. An
`info` event of the `tracing` target `rullst_ai::guardrail` gives the `reason`
code and the number of messages `replaced`, without their text.

An application that keeps its own history gets the same behaviour by marking
what it sends again with `Message::stored()`:

```rust,no_run
use rullst_ai::{AiClient, AiError, Message};

async fn next_turn(
    client: &AiClient,
    history: Vec<Message>,
    question: &str,
) -> Result<String, AiError> {
    let mut chat = client.chat().system("Answer concisely.");
    for message in history {
        chat = chat.message(message.stored());
    }
    chat.user(question).send().await
}
```

`StreamingAiClient::stream_chat` and the providers read the mark too, and
`ChatMemoryEntry::message()` returns messages that carry it. It never applies to
the last `user` message and what follows it: those fail the call when refused. Nor
does it apply to a `system` message: a refused instruction fails the call, marked
or not, because the model must not answer without it. An application that stores
its instructions rewrites such a row or sends them from code, and keeps values a
user chose out of them. Code is the better place: a stored instruction is sent
only while the history holds it. The service of `make:chat-session` sends the
newest 100 rows and, since 13.1.0, the newest 10 `system` rows whatever their
age; a service generated earlier no longer sends a `system` row once 100 newer
rows exist. The mark is not serialized, and a custom provider that
rebuilds messages with `Message::new` before it passes them on loses it.

With the opt-in umbrella `ai-sql-memory` feature, `SqlChatMemory` supplies a
dedicated SQLx Any pool and fixed schema for SQLite, PostgreSQL, MySQL, and
MariaDB. Its revision compare-and-swap rejects stale cross-process writers. It
does not retry the provider call, because doing so could duplicate cost or side
effects. Tenant and conversation IDs compare case-sensitively on every backend:
new MySQL/MariaDB tables use `ascii_bin` key columns, and every tenant-scoped
MySQL/MariaDB statement also compares the key byte-exactly, so an older
case-insensitive table fails closed until the migration in the
[crate README](https://github.com/Rullst/Rullst/tree/main/rullst-ai#upgrading-mysqlmariadb-chat-memory-tables)
is applied. The [AI integration tutorial](../6-ai-integration-tutorial.md#8-durable-chat-memory)
shows the complete setup and application-owned security/retention boundary.

## Tenant-aware RAG pipeline

`RagPipeline::answer` performs guarded embedding, calls a static-dispatch `RagRetriever`, applies
per-document and total Unicode-safe budgets, guards and masks every selected passage, generates a
grounded response, returns source metadata, and records one terminal audit event. It requires a
trusted `TenantContext`, rejects differently tagged documents, and fails with `RagError::NoContext`
instead of asking the model to answer without retrieved evidence.

The bundled `InMemoryRagRetriever` is a bounded tenant-partitioned cosine index for offline tests,
development, and small ephemeral datasets. It is neither durable nor distributed. A production
application can implement `RagRetriever` over ORM pgvector or Qdrant (the [Qdrant recipe](../recipes/qdrant.md)), but that adapter must bind the
trusted tenant and ownership predicates in the authoritative datastore. The pipeline's tag check is
defense in depth, not a replacement for datastore authorization.

The mandatory audit event stores the tenant, a SHA-256 correlation digest, counts, character budget,
and outcome. It deliberately omits raw questions, documents, embeddings, provider bodies, and model
answers. The digest is not encryption and can be guessed for low-entropy questions.
`DurableRagAuditTrail` and `DurableToolAuditTrail` provide bounded synchronous local files with
distinct version headers, SHA-256 frame integrity and restart/quota/corruption validation. They are
single-process writers and do not supply authenticity, rotation, retention, backup or external
delivery; multi-instance deployments can implement the same audit traits over their destination.

Follow the [tenant-bound RAG tutorial](../tutorials/41-tenant-bound-rag.md) for the complete offline
flow and production integration boundary.

## Versioned offline evals

The packaged `evals/guardrails-v1.json` corpus freezes deterministic injection,
jailbreak, and PII regressions. The repository gate validates unique IDs and
required categories, then runs every case across all six built-in transports in
offline mode. It is deliberately not presented as a safety benchmark:
adaptive attacks, tool selection, hallucination, and live provider/model
versions require separate eval suites.

## Strict egress policy

`EgressPolicy::strict()` starts with no permitted destination. After an exact
host allowlist is configured, `EgressFetcher` permits HTTPS and explicit ports,
blocks credentials/local/private/metadata/reserved addresses, validates every
DNS answer, pins those answers in a proxy-free reqwest client, verifies the
connected peer, follows redirects only after repeating policy, and bounds time
and streamed bytes. The fetcher is opt-in: it cannot protect arbitrary
application/provider HTTP clients, and tenant authorization, content schema and
data minimization remain caller contracts.

## Offline mode

OpenAI, Gemini, Anthropic, the DeepSeek preset, and compatible cloud endpoints use
deterministic offline mode when their API key is empty or begins with `mock_`.
The Ollama preset uses an empty or `mock_*` host; the compatible adapter also exposes an
explicit `mock` constructor. Plain `try_local` is deliberately live because no
credential is its valid loopback configuration. When credentials come from
end users rather than operator configuration, check `rullst_ai::is_mock_key` or
use the live-only constructors (`try_live`, `deepseek_live`, `ollama_live`,
`try_cloud_live`, `try_local_with_bearer_live`) so an empty or `mock_*` input
returns `AiError::ConfigError` instead of offline fixture text. An Ollama host is
not such an input: it is the address the server sends its requests to, over
plain HTTP and without refusing private or metadata addresses, so take it from
the application's configuration or an allowlist the application owns, never
from an end user. Offline branches return before
HTTP dispatch and cover each capability the provider declares. Unsupported
capabilities remain typed errors in offline mode.

`AiClient::auto()` checks `OPENAI_API_KEY` (with `OPENAI_BASE_URL` and `OPENAI_MODEL` for a
compatible endpoint), `ANTHROPIC_API_KEY`, `GEMINI_API_KEY`, `DEEPSEEK_API_KEY`, `GROQ_API_KEY`
(with `GROQ_MODEL`) and `OLLAMA_HOST` (with `OLLAMA_MODEL`, default `llama3`). If none is configured, it selects an offline OpenAI fixture
in development and test and returns `AiError::ConfigError` naming the variables in staging and production (since 13.0.0-rc.1);
it does not probe localhost implicitly. `OLLAMA_HOST` (and the host given to `OpenAiCompatibleProvider::ollama`)
is read the way Ollama reads it: a scheme-less `127.0.0.1:11434` or `localhost` means `http` and
port 11434 unless a port is named. A scheme-less host that is not loopback also means plain `http`,
which the preset accepts.

## JSON mode and structured output

JSON mode requests a parseable JSON value and deserializes it in Rust:

```rust,no_run
# use rullst_ai::{AiClient, AiError, providers::openai::OpenAiProvider};
# async fn example() -> Result<(), AiError> {
let client = AiClient::new(OpenAiProvider::new("mock_local"));
let value: serde_json::Value = client.json_prompt("Summarize this record").await?;
# let _ = value;
# Ok(())
# }
```

Native structured output requires an explicit schema and fails when the provider cannot enforce it:

```rust,no_run
# use rullst_ai::{AiClient, AiError, StructuredOutputSchema, providers::openai::OpenAiProvider};
# async fn example() -> Result<(), AiError> {
let client = AiClient::new(OpenAiProvider::new("mock_local"));
let schema = StructuredOutputSchema::new("answer", serde_json::json!({
    "type": "object",
    "properties": {"ok": {"type": "boolean"}},
    "required": ["ok"],
    "additionalProperties": false
}))?;
let value: serde_json::Value = client
    .structured_prompt_with_schema("Evaluate the input", &schema)
    .await?;
# let _ = value;
# Ok(())
# }
```

Provider-side schema enforcement and Rust deserialization do not replace application-specific
semantic validation. In offline mock mode the deterministic fixture follows at most 16 nesting
levels, 32 items per array and 4,096 generated values; larger schemas fail with
`AiError::InvalidSchema`.

## Current boundaries

Streaming for the native OpenAI transport (outside the compatible adapter),
provider-native tool execution loops, first-party external
vector-store `RagRetriever` adapters, maintained domain-specific evaluation
corpora, and compile-time schema derivation remain roadmap work. The
SQL memory does not supply raw-text encryption, ownership within a tenant,
retention or provider auditing; the in-memory vector utilities and tool registry
do not create an authorization boundary by themselves. Authenticated audit
delivery does not replace a durable outbox or certify a receiver's retention,
availability or security operations.
