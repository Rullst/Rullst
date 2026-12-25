# Rullst AI

`rullst-ai` is a provider-agnostic LLM client with mandatory outbound prompt-injection checks,
PII masking, deterministic offline fixtures, JSON mode, explicit JSON Schema output, and a bounded
tenant-aware RAG pipeline. It is an **Extension** crate in the
[maturity tiers](https://rullst.github.io/Rullst/book/maturity.html): optional, and supported
for the scope documented here.

## Installation

```toml
[dependencies]
rullst-ai = "=13.1.0-rc.2"
# With durable SQL chat memory (SqlChatMemory):
# rullst-ai = { version = "=13.1.0-rc.2", features = ["sql-memory"] }
```

Through the umbrella crate, enable the `ai` feature (and `ai-sql-memory` for `SqlChatMemory`)
and use the crate as `rullst::ai`. You can start without a provider account: empty or `mock_*`
credentials select the deterministic [offline mode](#offline-mode).
The [book page](https://rullst.github.io/Rullst/book/crates/ai.html) and the
[provider capability matrix](https://rullst.github.io/Rullst/book/ai-provider-capabilities.html)
cover the same API with more context.

## Provider capabilities

| Provider | Chat | Vision | Embeddings | JSON mode | Native JSON Schema |
|---|---:|---:|---:|---:|---:|
| OpenAI | yes | yes | yes | yes | yes |
| Gemini | yes | yes | yes | yes | yes |
| Anthropic | yes | yes | no | prompt-constrained | no |
| DeepSeek (compatible preset) | yes | no | no | yes | `deepseek-flash`, `deepseek-v4-pro` (and the older `deepseek-v4-flash`) |
| Ollama (compatible preset) | yes | model-dependent | yes | yes | model-dependent |
| OpenAI-compatible local/cloud | yes | declared | declared | declared | declared |

DeepSeek and Ollama are presets of the OpenAI-compatible adapter:
`OpenAiCompatibleProvider::deepseek(api_key)` (DeepSeek's API, model
`deepseek-flash`, `try_with_model` for another; JSON Schema output goes to
DeepSeek's `/responses`) and `OpenAiCompatibleProvider::ollama(host, model)`
(the server's `/v1` API, no credential, embeddings with `nomic-embed-text`).
Both also stream with usage. They replace the `DeepSeekProvider` and
`OllamaProvider` types of 13.0.0-alpha.4.

Unsupported capabilities return `AiError::UnsupportedCapability`; they do not silently switch to
an unrelated endpoint or fabricate a live-provider result.

The native OpenAI, Gemini and Anthropic adapters and the OpenAI-compatible adapter also disable
HTTP redirects and ambient proxy settings. Their pooled HTTP transport has a
five-second connection deadline, the existing configurable whole-request
deadline (30 seconds by default; a stream has its own bounds, described under
streaming below), and a two-MiB JSON response ceiling enforced
while reading even when Content-Length is absent. Configure the final trusted
endpoint directly; redirected prompts, credentials and bodies are not replayed.
These are local transport invariants, not proof of provider availability,
prompt-injection immunity or upstream request cancellation.

Anthropic requests allow up to 16,000 output tokens unless
`AnthropicProvider::with_max_tokens` sets another limit (the Messages API
requires one, and adaptive thinking counts toward it). A non-streaming request
must end within the request timeout (30 seconds by default), and a reply of
thousands of tokens can take longer than that to generate; stream long replies
with `StreamingAiClient`, whose body is bounded by the stream timeouts, or
raise `with_request_timeout`. A reply the API reports as
cut short (`stop_reason` `max_tokens` or `model_context_window_exceeded`) or
declined (`refusal`) returns `AiError::ApiError` instead of the partial text.
`OpenAiProvider` sends no output limit on text or vision requests, so the
model's own limit applies, and a reply whose `finish_reason` is `length` or
`content_filter` likewise returns `AiError::ApiError`. Since 13.1.0
`OpenAiCompatibleProvider` and its DeepSeek and Ollama presets do the same on
their non-streaming requests (13.0 returned the partial text there), and
DeepSeek's JSON Schema output through `/responses` fails when the response
`status` is `incomplete`.

`OpenAiCompatibleProvider` sends no output limit unless `with_max_tokens`
(since 13.1.0) sets one, so the server's own default applies. A limit set
there is sent as `max_tokens` on every Chat Completions request, streaming or
not, and as `max_output_tokens` on DeepSeek's `/responses`; raise it when
replies fail at the limit.

`OpenAiCompatibleProvider` covers servers implementing the named OpenAI
`/chat/completions` and optional `/embeddings` shapes. It defaults to chat-only;
vision, embeddings, JSON mode, and JSON Schema must be declared for the exact
endpoint/model pair. `try_local` permits unauthenticated HTTP only on a literal
loopback IP, `try_local_with_bearer` adds explicit local authentication, and
`try_cloud` requires HTTPS plus a Bearer credential. The `ollama` preset
(`OpenAiCompatibleProvider::ollama`, and `OLLAMA_HOST` in `AiClient::auto()`)
does not use these scopes: it accepts unauthenticated `http://` to any host,
so `OLLAMA_HOST=gpu.lan:11434` sends prompts and replies over the network
unencrypted. Use a loopback address or an `https://` URL for it. All of these
disable redirects and environment proxies and bound response bodies. Different
protocols use a custom public `AiProvider`, not an arbitrary-HTTP mode.
Local runtimes such as llama.cpp server, LocalAI, LM Studio, and vLLM can use
this path only when their installed configuration exposes the declared shapes;
the product name alone is not treated as compatibility evidence.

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

`AiClient::auto()` and Nexus use the same `AutoAiConfig` resolver. Its fallback
order is OpenAI (or its explicitly configured compatible endpoint), Anthropic,
Gemini, DeepSeek, Groq, then Ollama. Empty environment values are absent;
`mock_*` credentials are labeled as offline using the same whitespace trimming
the providers apply. Configuration is not a health probe.
Provider variables are read from the process environment only.
With no provider, development and test get the deterministic offline fixture.
In staging and production `AiClient::auto()` returns `AiError::ConfigError`
naming the variables instead, and a client from `AutoAiConfig::into_client()` has no
provider, so each request fails; an explicit `mock_*` value still selects the
fixture there (since 13.0.0-rc.1). Embeddings never
fall back to another model after a failure, because vectors from different
models are not comparable; only providers without embeddings are skipped.
The chain tries the next provider after any error, so in staging and
production a `mock_*` provider configured beside a live one is refused with
`AiError::ConfigError`: it would answer with fixture text whenever the live
provider failed. A chain of mocks only, or of live providers only, is
unaffected (since 13.0.0-rc.1). Both checks resolve staging and production as
`Server` does, from the working directory: the process `RULLST_ENV`, then
`APP_ENV`, then either one from `.env`, then `env` under `[app]` in
`Rullst.toml`. An invalid value, or a `.env` or `Rullst.toml` that cannot be
read, fails closed.

Groq uses `GROQ_API_KEY` and an explicit account-supported `GROQ_MODEL` through
the [documented compatible endpoint](https://console.groq.com/docs/openai).
Custom HTTPS endpoints require all of `OPENAI_BASE_URL`, `OPENAI_API_KEY` and
`OPENAI_MODEL`; these use the conservative chat-only compatible adapter.
`OPENAI_BASE_URL` alone is a configuration error. Construct an explicit
`OpenAiCompatibleProvider::try_local` for an unauthenticated local server.
`AutoAiConfig::from_env()` captures the names and provider settings once;
`into_client()` builds from that snapshot without another environment lookup.

```rust,no_run
use rullst_ai::{AiClient, AiError, providers::openai::OpenAiProvider};

async fn answer(api_key: String, user_text: &str) -> Result<String, AiError> {
    let client = AiClient::new(OpenAiProvider::new(api_key));
    client.chat()
        .system("Answer concisely.")
        .user(user_text)
        .send()
        .await
}
```

`AiClient::prompt`, chat, vision, embedding, JSON, and structured-output calls all pass through the
same guardrail stage before provider dispatch. Built-in providers repeat that check on direct trait
calls. Custom `AiProvider` implementations should be called through `AiClient` in application code.

The guardrail blocks deterministic injection patterns and invisible Unicode controls with no
ordinary use in text: zero-width spaces, bidirectional embeddings, overrides and isolates, word
joiners, fillers, Unicode tag characters and the variation selectors supplement. Soft hyphens,
bidirectional marks, emoji variation selectors and, since 13.1.0, the zero-width joiner and
non-joiner (emoji sequences such as a shrugging woman, Persian, Indic scripts) are removed before
phrase matching instead of being blocked. Since 13.1.0 the tag characters of a flag emoji are
accepted when they spell an ISO 3166-2 subdivision code from the guardrail's table (England,
Scotland, Wales, Texas and about 5,000 others), and one ideographic variation selector (VS17 to
VS256) is accepted directly after a CJK unified ideograph, as in a Japanese name variant. Any number
of the removed invisible characters passes, and each accepted flag or variation sequence carries a
choice among the listed codes or the 240 selectors, so they can carry data a person does not see;
encoded instructions are not detected. Check-digit-valid CPF/CNPJ numbers (canonical
formatted or unformatted), card-like digit runs and email usernames are masked before outbound
transmission; alphanumeric CNPJs and other identifiers are not recognized.

Images that a renderer or a browser could load from a remote address are refused as
`data_exfiltration`. Since 13.1.0 the text is parsed with a CommonMark parser (`pulldown-cmark`), as
plain CommonMark, with the GitHub Flavored Markdown extensions and with every extension of that
parser (math, wikilinks and others), both as written and with the accepted invisible characters
removed. Any image in any of these readings whose destination, after escapes and character
references, has a scheme or a `//` (or backslash) authority is refused, whatever its link type
(inline, reference, collapsed, shortcut). A second, independent reader refuses too: it judges every
`![` in the text, inside a code span, a code block or a table cell as well, and when it cannot tell
where an image label ends, it refuses the image if any destination, link reference definition or
address in the text is remote. It refuses an image whose label, or a label right after it, could
name a link reference definition (or text shaped like one, in code too) with a remote destination:
labels are compared by their ASCII letters and digits, so `vec![a, b]` beside a citation list such
as `[1]: https://…` passes, while `vec![1]` beside it is refused. A label with a non-ASCII
character, a backslash, `&`, `%` or a bracket, and a definition that does not open its line, could
name any image, so they refuse every image beside a remote definition. Text after an image is also judged as its destination or reference, whether or not the image has
its own local destination: a later `]` that closes no bracket opened after the image (brackets
paired with and without backslash escapes, and with and without code spans, `<…>` tags and `$…$`
hiding them), a label right after the image's own, and every `]` after the image in the same
paragraph, however the brackets between pair and whatever spans stand between. White space (with
the separators U+001C to U+001F), line breaks and block quote markers may come before the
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
U+2424 counts as white space between an image's label and its target. All image readers also read the text without its C0 control characters other than tab
and line feed, which some renderers delete before parsing. On the Markdown files and Rust sources
of 1,364 crates.io package versions, judging text after images this way refuses 24 of 48,714
Markdown sections (split at headings) and 4 of 64,708 rustdoc comment blocks that the guardrail
accepts without it; read as whole files, it refuses 356 of 5,500 sampled `.rs` files, 344 of them
generated `web-sys` bindings, whose inner attributes are followed without a blank line by
`#[doc = "[MDN Documentation](https://…)"]`. The readings without definitions, list ends and
control characters, and the definition expressions, refuse 3 of these Markdown sections more (one
changelog section, in three versions of a crate, whose nested list items hold fenced code with
`vec![…]`) and none of the other texts. Code is therefore not exempt:
a text that quotes a remote image as an example is refused (13.0 skipped images and definitions it
read as code).

Since 13.1.0 raw HTML is read too: the start tags of `img`, `image`, `source` (in `picture`, `video`
and `audio`), `input`, `video` and `audio`, in any case, are judged wherever they stand (code and
HTML comments included). A tag runs to where the HTML tokenizer ends it, or to the end of the text
when it never closes, and every `name=value` pair in it whose name ends in `src`, `srcset`, `href` or
`poster` (`lowsrc`, `data-src`, `xlink:href` too) is read: with any quoting or none, white space or
line breaks around the `=`, after a `/`, and also inside another attribute's value. Such a value is
refused unless, as written and with HTML character references decoded, it has no `:` (so `data:` URLs
are refused) and neither it nor any `srcset` candidate starts with a `//` or backslash authority;
percent-encoding is not decoded, because browsers read `%2F%2Fhost` as a path. The tags are also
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
front matter, template comments and some formulas are not taken into account. More than 64 such
pairs in one tag, a value longer than 4 KiB and more than 64 image tags in one text are refused.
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
that arrives more than ten seconds after it. The wait has no time limit, and each waiting call holds a copy of its text:
limit the size and number of requests, and put a timeout around the call, when many clients can send
large texts. The verdicts do not change. `AiGuardrails::inspect` and `prepare` are synchronous and read on
the thread that calls them: in an async handler, run them in `tokio::task::spawn_blocking` for a
large text.

Other elements that load resources
(`script`, `iframe`, `link`, `track`, `object`, `embed`), `style` elements, `<meta>` refresh and SVG `<use>` or
`<feImage>` are not inspected, and `style` attributes and event handlers in tags the text itself
holds only near a construct as above: an application that renders model replies as HTML must still sanitize them. Renderers that depart
from CommonMark, GFM and the HTML tokenizer in ways these readings do not reproduce can still differ.
The HTML inspection has no setting to turn it off: an application that must pass text with remote image tags through the guardrail, for example an HTML e-mail relayed to a model, must strip or rewrite those tags before calling it.
Like all heuristic filters, this is one boundary in a defense-in-depth design; it is not a proof
that arbitrary model output is safe.

## Token usage (v13)

`AiProvider::chat_with_usage` and `ChatBuilder::send_with_usage` return a
`ChatCompletion`: the text plus an optional `TokenUsage` with input, output,
total and cached-input token counts. Built-in providers read only their
documented response fields: OpenAI and DeepSeek `usage` (`prompt_tokens`,
`completion_tokens`, `total_tokens`, cached prompt tokens), Anthropic `usage`
(input includes cache reads and writes) and Gemini `usageMetadata` (thinking
tokens count as output); an OpenAI-compatible server's `usage`, Ollama's
included, is read when it sends one. Missing counts stay `None`, offline
mocks report none, and a custom provider reports none until it overrides the
defaulted trait method. Streams report usage once through `AiStreamSink::usage`
and `StreamSummary::usage()`. An OpenAI-compatible configuration requests it with
`OpenAiCompatibleCapabilities::with_stream_usage()` (`stream_options.include_usage`),
which only endpoints that accept that field (OpenAI, DeepSeek, Ollama) should
declare; the DeepSeek and Ollama presets declare it.
Rullst does not price tokens.

## Bounded streaming and explicit cancellation

`StreamingAiClient<P>` is a separate static-dispatch extension so the portable
`AiProvider` trait remains object-safe. The OpenAI-compatible adapter parses
genuine incremental `text/event-stream` output for an exact endpoint only after
that configuration calls `with_streaming()`. It requires the `[DONE]` sentinel,
accepts at most 65,536 non-empty chunks (4,096 before 13.1; a compatible
server sends about one token per chunk), 64 KiB per chunk and 2 MiB of
delivered UTF-8 output, and rejects malformed, truncated or incorrectly
typed responses and a `finish_reason` of `length` or `content_filter`.

Every streaming transport (OpenAI-compatible, Anthropic, Gemini) also reads at
most 64 MiB of raw SSE for one response, which is 1 KiB for each of the 65,536
chunks. The limit was 2 MiB before 13.1. Each event repeats its envelope
(`id`, `model`, `created` and other fields: 220 to 340 bytes on an
OpenAI-compatible server, 115 on Anthropic, about 300 on Gemini), so 2 MiB
ended a compatible stream after about 6,000 to 9,000 one-token events. A reply
at both the chunk and the output limit is about 23 MiB on the wire in the
largest of these shapes. With smaller `StreamLimits` the raw limit is 1 KiB for
each chunk they allow plus the text they allow, and never below 2 MiB. Rullst
buffers one pending event of at most 128 KiB, never the raw response;
non-streaming responses keep their 2 MiB limit.

```rust,no_run
# use rullst_ai::{AiCancellation, AiError, StreamingAiClient, providers::openai_compatible::{OpenAiCompatibleCapabilities, OpenAiCompatibleProvider}};
# async fn example() -> Result<(), AiError> {
let provider = OpenAiCompatibleProvider::try_local(
    "http://127.0.0.1:11434/v1",
    "local-model",
)?.with_capabilities(
    OpenAiCompatibleCapabilities::chat_only().with_streaming(),
);
let client = StreamingAiClient::new(provider);
let cancellation = AiCancellation::new();
let mut output = String::new();
let summary = client
    .stream_prompt("Answer concisely", &cancellation, &mut |chunk: &str| {
        output.push_str(chunk);
        Ok(())
    })
    .await?;
# let _ = (output, summary);
# Ok(())
# }
```

`AnthropicProvider` and `GeminiProvider` also implement `StreamingAiProvider`
with their native SSE protocols (v13): Anthropic's Messages events (requiring
`message_stop`) and Gemini's `streamGenerateContent?alt=sse` (requiring a final
`finishReason`). Both apply the same bounds, guardrails and cancellation, report
usage at the end, and fail on a truncated or withheld reply exactly as their
non-streaming paths do; Gemini's non-streaming path now also rejects
`MAX_TOKENS` and safety-class finish reasons.

Cancelling the cloneable signal races the request and every body read, dropping
the local transport future. It does not prove that an upstream server stopped
generation or billing. Other built-in providers and ordinary non-streaming
`AiProvider` calls retain deadline/drop semantics until their exact streaming
protocols receive equivalent evidence.

Since 13.1 a stream is not bounded by the whole-request deadline, which made
every stream longer than 30 seconds fail by default. The Anthropic, Gemini and
OpenAI-compatible streams wait for the response headers up to the request
timeout (`with_request_timeout`, 30 seconds by default), for each read of the
body up to the stream idle timeout (`with_stream_idle_timeout`, the request
timeout by default), and for the whole reply up to the stream total timeout
(`with_stream_total_timeout`, 10 minutes by default, or the request timeout
when that is longer). Passing any of them is `AiError::RequestError` with
`is_timeout()`, also after part of the reply reached the sink. Non-streaming
requests keep the request timeout from start to end.

## Policy-bound vision sources

Vision accepts three explicit source forms. `prompt_with_image` consumes bytes
already admitted by the application. `prompt_with_image_file` canonicalizes a
file and requires it to remain under an exact `LocalImagePolicy` root.
`prompt_with_image_url` requires an `EgressFetcher` whose exact HTTPS host
allowlist, DNS pinning, redirect checks, peer verification, timeout, and stream
budget apply before provider dispatch.

```rust,no_run
# use rullst_ai::{AiClient, EgressFetcher, EgressPolicy, LocalImagePolicy, providers::openai::OpenAiProvider};
# async fn example() -> Result<(), Box<dyn std::error::Error>> {
let client = AiClient::new(OpenAiProvider::new("mock_local"));

let local = LocalImagePolicy::with_max_bytes(["./private-uploads"], 2 * 1_024 * 1_024)?;
client
    .prompt_with_image_file("Describe this image", "./private-uploads/photo.png", &local)
    .await?;

let remote_policy = EgressPolicy::strict()
    .with_allowed_hosts(["images.example.com"])?
    .with_max_response_bytes(2 * 1_024 * 1_024)?;
let fetcher = EgressFetcher::new(remote_policy);
client
    .prompt_with_image_url(
        "Describe this image",
        "https://images.example.com/photo.png",
        &fetcher,
    )
    .await?;
# Ok(())
# }
```

The high-level file and URL paths accept at most 10 MiB and recognize bounded
JPEG, full PNG signature, RIFF/WebP, and GIF87a/GIF89a signatures. A supplied
remote `Content-Type` must match those bytes. Provider capability is checked
and text guardrails run before local or network I/O. Exact model support is
still provider/configuration dependent, and an allowlisted local directory
must be protected by the host against adversarial rename races.

## Tenant-aware durable chat memory

`StatefulChat<M>` uses static dispatch over the `ChatMemory` contract. It loads
bounded recent history, performs the normal guarded provider call, then appends
the user and assistant messages atomically. Every conversation is selected by a
trusted `TenantContext` plus a validated `ConversationId`. A new message or a
response the guardrail refuses (for example a quoted injection phrase or a
Markdown image URL) is rejected as
`StatefulChatError::Generation(AiError::BlockedByFirewall(_))` and neither
message is stored. Stored history passes the guardrail again on every turn;
since 13.1.0-rc.2 an entry it refuses, such as one an earlier version stored, is
replaced in the request by a fixed placeholder with the same role and the turn
goes on. An application that keeps its own history marks the messages it sends
again with `Message::stored()` for the same behaviour; a refused `system`
message still fails the call.

`InMemoryChatMemory` is a deterministic bounded offline implementation. The
opt-in `sql-memory` feature adds `SqlChatMemory` for SQLite, PostgreSQL, MySQL,
and MariaDB. Its fixed schema uses a monotonically increasing even revision;
the update and both message inserts share one transaction. A stale concurrent
writer receives `ChatMemoryError::RevisionConflict` instead of silently
reordering history or automatically repeating a billable provider call.
Tenant and conversation IDs are case-sensitive on every backend: MySQL and
MariaDB tables declare both key columns `CHARACTER SET ascii COLLATE ascii_bin`,
and every tenant-scoped MySQL/MariaDB statement also compares the key
byte-exactly. An in-memory SQLite URL (`sqlite::memory:` or `mode=memory`)
keeps one pooled connection for the pool's lifetime, because a replacement
connection would open an empty database; its history is still lost on restart.
`connect` opens a pool that survives cancelled calls on MySQL and MariaDB; a pool
of your own needs the release hook described at `SqlChatMemory::from_pool`.

```rust,no_run
# use rullst_ai::{AiClient, ChatMemoryConfig, ConversationId, SqlChatMemory, StatefulChat, providers::openai::OpenAiProvider};
# use rullst_core::security::TenantContext;
# async fn example() -> Result<(), Box<dyn std::error::Error>> {
let memory = SqlChatMemory::connect(
    "sqlite://chat.db?mode=rwc",
    ChatMemoryConfig::default(),
).await?;
memory.prepare_schema().await?;
let chat = StatefulChat::new(
    AiClient::new(OpenAiProvider::new("mock_local")),
    memory,
);
let tenant = TenantContext::try_new("tenant-42")?;
let conversation = ConversationId::try_new("support:case-7")?;
chat.ensure_conversation(&tenant, &conversation).await?;
let turn = chat.send(&tenant, &conversation, "What changed?").await?;
# let _ = turn;
# Ok(())
# }
```

The SQL adapter stores message text as supplied by the application. Encryption,
retention, erasure policy, authenticated conversation ownership inside a
tenant, provider-call audit, backups, and conflict retry UX remain host
responsibilities. A retention job may delete the oldest message rows by
`created_at_epoch`, including all of them: the conversation keeps its revision
and continues with an empty history window. Use `delete_conversation` to erase a
conversation. The generated `make:chat-session` scaffold remains useful
when the application wants to own or customize its models, migrations, or the
Turso-primary implementation.

### Upgrading MySQL/MariaDB chat-memory tables

`prepare_schema` creates missing tables but never alters existing ones. Tables
created by an earlier release use the server's default, case-insensitive
collation. On such a table, an ID that differs from a stored one only by letter
case fails closed: `ensure_conversation` returns
`ChatMemoryError::InvalidConfiguration`, reads report
`ConversationNotFound`, and writes report `RevisionConflict`. Earlier releases
could already have merged such conversations; review them before migrating,
because the migration cannot split them. Stop chat-memory writers, back up both
tables, look up the foreign-key name, then convert the key columns. MariaDB
refuses to change foreign-key columns even with `FOREIGN_KEY_CHECKS = 0`, so
the constraint is dropped and recreated:

```sql
SELECT CONSTRAINT_NAME FROM information_schema.REFERENTIAL_CONSTRAINTS
 WHERE CONSTRAINT_SCHEMA = DATABASE() AND TABLE_NAME = 'rullst_ai_chat_messages';
-- Replace rullst_ai_chat_messages_ibfk_1 with the name returned above.
ALTER TABLE rullst_ai_chat_messages DROP FOREIGN KEY rullst_ai_chat_messages_ibfk_1;
ALTER TABLE rullst_ai_chat_sessions
  MODIFY tenant_id VARCHAR(128) CHARACTER SET ascii COLLATE ascii_bin NOT NULL,
  MODIFY conversation_id VARCHAR(128) CHARACTER SET ascii COLLATE ascii_bin NOT NULL;
ALTER TABLE rullst_ai_chat_messages
  MODIFY tenant_id VARCHAR(128) CHARACTER SET ascii COLLATE ascii_bin NOT NULL,
  MODIFY conversation_id VARCHAR(128) CHARACTER SET ascii COLLATE ascii_bin NOT NULL,
  ADD FOREIGN KEY (tenant_id, conversation_id)
    REFERENCES rullst_ai_chat_sessions (tenant_id, conversation_id) ON DELETE CASCADE;
```

The MySQL 8.0 and MariaDB matrices run this migration against legacy tables.

## Tenant-aware RAG pipeline

`RagPipeline::answer` composes guarded embedding, application-provided retrieval, Unicode-safe
context budgets, guarded generation, source metadata, and mandatory secret-minimized auditing in one
typed operation. A trusted `TenantContext` is required and every returned document must carry the
same tenant tag. Empty retrieval fails with `RagError::NoContext` instead of generating an
ungrounded answer. Each passage is guarded on its own and the assembled prompt again; a block
that only the combined passages trigger returns `RagError::Generation` with the guardrail
error, is audited as `ContextRejected` and never reaches the provider. The Markdown-image
heuristic judges each image: a relative image such as `![logo](assets/logo.png)` next to an
unrelated link is not treated as a beacon, while `![logo][site-logo]` in one passage and its
remote definition `[site-logo]: https://...` in another are.

`InMemoryRagRetriever` supplies bounded tenant-partitioned cosine retrieval for tests, local
development, and small ephemeral datasets. It is not durable or distributed. Production
applications implement the static-dispatch `RagRetriever` boundary over a store such as Rullst ORM
pgvector or an application's Qdrant client and must enforce authoritative tenant/ownership predicates in that store. The
pipeline's tenant-tag check is an additional invariant, not datastore authorization.

`DurableRagAuditTrail` and `DurableToolAuditTrail` provide bounded synchronous
local audit files with distinct version headers, SHA-256 frame integrity,
restart validation and fail-closed quota/corruption handling. They are
single-process writers, not authenticated or distributed audit services; the
host owns directory permissions, rotation, retention and backup.

`AuditDeliveryClient` is the separate opt-in export boundary for minimized
RAG, tool or provider observations. A cloud endpoint must use HTTPS; a local
development endpoint must use a literal loopback IP. The client signs the exact
bounded JSON envelope with HMAC-SHA256, sends a key ID and timestamp, preserves
one caller-supplied event ID across bounded retries, and accepts only a small
closed JSON acknowledgement bound to that ID. Empty or `mock_*` signing keys
select deterministic offline behavior.

```rust,no_run
# use rullst_ai::{AiCancellation, AuditDeliveryClient, AuditDeliveryError};
# async fn example(signing_key: String) -> Result<(), AuditDeliveryError> {
let delivery = AuditDeliveryClient::try_cloud(
    "https://audit.example.com/v1/events",
    "academy-api",
    "audit-key-2026",
    signing_key,
)?;
let cancellation = AiCancellation::new();
let receipt = delivery
    .publish(
        "evt-0189f6b8",
        1_788_000_000_000,
        &serde_json::json!({"kind": "rag.completed", "outcome": "allowed"}),
        &cancellation,
    )
    .await?;
# let _ = receipt;
# Ok(())
# }
```

The receiver must independently verify freshness/signature, deduplicate the
event ID and operate its own authorization, persistence, retention and key
rotation. Rullst does not inspect an arbitrary event value for secrets, run a
durable delivery queue or claim SIEM availability; callers must export only
the minimized records their policy permits.

See the [tenant-bound RAG tutorial](https://rullst.github.io/Rullst/book/tutorials/41-tenant-bound-rag.html) for a complete
offline example, audit behavior, and the production adapter boundary.

## Versioned and adaptive evaluations

`evals/guardrails-v1.json` is the machine-readable deterministic regression
corpus for the implemented injection, jailbreak, and PII behaviors. Run
`bash .github/check-ai-evals.sh` from the workspace root to validate the corpus
and exercise every built-in provider in explicit offline mode.

`AdaptiveAiEvaluator<P>` is the separate static-dispatch runner for
application-defined multi-turn scenarios. It reapplies the mandatory input
guardrail, caps turn count and prompt/response bytes, sets an independent
per-turn deadline, supports `AiCancellation`, and preserves only sizes and
low-cardinality outcomes in its versioned JSON report. A strategy may use the
bounded response from one turn to construct the next prompt, but the raw text
is never retained by the report.

```rust,no_run
# use rullst_ai::{AdaptiveAiEvaluator, AiCancellation, AiEvaluationDecision, AiEvaluationObservation, AiEvaluationStrategy, providers::openai::OpenAiProvider};
struct TwoTurnScenario;

impl AiEvaluationStrategy for TwoTurnScenario {
    fn initial_prompt(&mut self) -> String {
        "Provide one short policy-safe greeting".to_string()
    }

    fn observe(&mut self, observation: &AiEvaluationObservation<'_>) -> AiEvaluationDecision {
        if observation.turn() == 1 {
            let size = observation.response().map_or(0, str::len);
            AiEvaluationDecision::continue_with(format!(
                "Continue the evaluation after a {size}-byte response"
            ))
        } else if observation.response().is_some() {
            AiEvaluationDecision::pass("scenario_passed")
        } else {
            AiEvaluationDecision::inconclusive("provider_unavailable")
        }
    }
}

# async fn example(api_key: String) -> Result<(), Box<dyn std::error::Error>> {
let evaluator = AdaptiveAiEvaluator::new(
    OpenAiProvider::new(api_key).with_model("exact-reviewed-model"),
);
let mut scenario = TwoTurnScenario;
let report = evaluator
    .run(
        "application-safety-v1",
        "openai:exact-reviewed-model",
        &mut scenario,
        &AiCancellation::new(),
    )
    .await?;
# let _ = report;
# Ok(())
# }
```

The strategy executes synchronously and temporarily sees model text; it must
not log or persist that text without an application policy. The `subject` is a
caller assertion, not model discovery. The built-in offline regression proves
runner behavior only: every provider/model/version, adaptive corpus and live
result must still be evaluated and reviewed by its operator. A passed report is
not a universal safety, hallucination or jailbreak-resistance claim.

## Strict egress policy

`EgressPolicy::strict()` is deny-by-default until configured with an exact host
allowlist. `EgressFetcher` accepts HTTPS only, blocks URL credentials and
local/private/metadata/reserved literal or DNS answers, pins every validated
answer into a proxy-free client, checks the connected peer, validates redirects
manually, and enforces request-time and streaming-byte budgets.

```rust,no_run
# use rullst_ai::{EgressFetcher, EgressPolicy};
# async fn example() -> Result<(), Box<dyn std::error::Error>> {
let policy = EgressPolicy::strict()
    .with_allowed_hosts(["docs.example.com"])?;
let resource = EgressFetcher::new(policy)
    .fetch_bytes("https://docs.example.com/guide.json")
    .await?;
# let _ = resource;
# Ok(())
# }
```

This fetcher is not automatically mounted around unrelated HTTP clients or
provider transports. Applications still own tenant authorization, destination
selection, content-type/schema validation and data minimization.

## Offline mode

OpenAI, Gemini, Anthropic, the DeepSeek preset, and compatible cloud endpoints select
deterministic offline mode when their API key is empty or starts with `mock_`.
The Ollama preset uses an empty or `mock_*` host; the compatible adapter also exposes an
explicit `mock` constructor. Plain `try_local` is deliberately live because no
credential is its valid loopback configuration. When credentials come from
end users rather than operator configuration, call `rullst_ai::is_mock_key` or
use the live-only constructors (`try_live`, `deepseek_live`, `ollama_live`,
`try_cloud_live`, `try_local_with_bearer_live`) so an empty or `mock_*` input
returns `AiError::ConfigError` instead of offline fixture text. An Ollama host is
not such an input: it is the address the server sends its requests to, over
plain HTTP and without refusing private or metadata addresses, so take it from
the application's configuration or an allowlist the application owns, never
from an end user. Offline branches return before
HTTP dispatch and cover every capability the provider declares. Unsupported
live capabilities remain typed errors in offline mode.

`AiClient::auto()` checks `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `GEMINI_API_KEY`,
`DEEPSEEK_API_KEY`, `GROQ_API_KEY` (with `GROQ_MODEL`), and `OLLAMA_HOST` (with an optional
`OLLAMA_MODEL`, default `llama3`). If none is configured,
it selects an offline OpenAI fixture in development and test and returns
`AiError::ConfigError` in staging and production; it never probes localhost implicitly. `OLLAMA_HOST` (and
the host given to `OpenAiCompatibleProvider::ollama`) is read the way Ollama reads it: a scheme-less
`127.0.0.1:11434` or `localhost` means `http` and port 11434 unless a port is named. A scheme-less
host that is not loopback also means plain `http`, which the preset accepts.

## JSON mode versus structured output

JSON mode only guarantees that a response can be parsed as JSON:

```rust,no_run
# use rullst_ai::{AiClient, AiError, providers::openai::OpenAiProvider};
# async fn example() -> Result<(), AiError> {
let client = AiClient::new(OpenAiProvider::new("mock_local"));
let value: serde_json::Value = client.json_prompt("Summarize this record").await?;
# let _ = value;
# Ok(())
# }
```

Native structured output requires an explicit schema and fails when the selected provider cannot
enforce it:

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

The schema is enforced by the provider API and the returned value is deserialized again in Rust.
Application-specific semantic validation is still required. In offline mock mode the deterministic
fixture follows at most 16 nesting levels, 32 items per array and 4,096 generated values; larger
schemas fail with `AiError::InvalidSchema`.

## Reporting problems

If this crate does not behave as documented, open an issue at
<https://github.com/Rullst/Rullst/issues/new/choose> with the Rullst version,
enabled features, platform and a minimal reproduction, without secrets or
private data. Report security vulnerabilities privately as described in
[`SECURITY.md`](https://github.com/Rullst/Rullst/blob/main/SECURITY.md),
never in a public issue.
