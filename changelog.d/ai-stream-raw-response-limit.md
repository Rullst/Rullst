### Fixed

- The streaming transports of `rullst-ai` (OpenAI-compatible, Anthropic,
  Gemini) read up to 64 MiB of raw server-sent events for one reply, up from
  2 MiB. Every event repeats `id`, `model`, `created` and other fields (220 to
  340 bytes on OpenAI-compatible servers, measured on the providers' documented
  event formats), so a stream of one token per event failed with
  `AiError::StreamProtocol("response bytes exceed the stream byte limit")`
  after about 6,000 to 9,000 events, well before the 65,536 chunks and 2 MiB of
  text that `StreamLimits` allows. 64 MiB is 1 KiB for each of the 65,536
  chunks; a reply at both limits is about 23 MiB on the wire. A caller with
  smaller `StreamLimits` gets a smaller raw limit: 1 KiB for each chunk they
  allow plus the text they allow, and never less than 2 MiB. Memory use does
  not change: only the pending event (at most 128 KiB) is buffered. Responses
  that are not streamed keep their 2 MiB limit.
