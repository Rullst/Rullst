### Fixed

- `rullst-ai` and `make:chat-session`: a conversation whose stored history
  held a message that the 13.1 guardrail refuses, such as a reply of 13.0.0
  with an HTML image example, a linked badge or `vec![x]` beside a link,
  failed on every later turn with `BlockedByFirewall("data_exfiltration")`.
  `StatefulChat` now sends a fixed placeholder with the same role in its
  place and the turn goes on; the refused text does not reach the provider,
  the stored row is unchanged, and a `tracing` event gives the reason code and
  the count. The new message of a turn is judged as before, and a refused
  `system` message still fails the call. An application
  that sends its own history again marks each message with the new
  `Message::stored()` and adds it with the new `ChatBuilder::message`.
- `make:chat-session`: the generated service saved the user's message before
  the guardrail judged it, so a refused message stayed in the history. It is
  now judged first, as written and with personal data masked, and a message
  this check refuses is not saved. A service generated earlier
  is not rewritten: the migration guide shows the edit under
  [Stored conversations](https://github.com/Rullst/Rullst/blob/main/docs/src/migration-v13.md#stored-conversations).
