### Changed

- `RealtimeSse::channel` and `channel_revalidated` encode each message once,
  when `Channel::broadcast` publishes it, and every stream of the channel
  writes the same bytes. Before, each stream received its own copy of the
  message and encoded it again, so one 64 KiB message to 1,024 streams copied
  and encoded about 128 MiB; in a release-build measurement of 20 such
  messages to 1,024 streams (read in process, without sockets) the time until
  every stream had read them fell from 156 ms to 6.7 ms. The bytes on the
  wire are unchanged. Streams of
  `subscribe`/`subscribe_revalidated` still encode per stream;
  `cargo rullst make:chat` now streams the room by channel name with
  `channel_revalidated`, so its streams share the encoding, and opens the
  stream before the member joins the room's presence.
