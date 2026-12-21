### Changed

- `RealtimeSse::channel` and `channel_revalidated` encode each message once,
  when `Channel::broadcast` publishes it, and every stream of the channel
  writes the same bytes. Before, each stream received its own copy of the
  message and encoded it again, so one 64 KiB message to 1,024 streams copied
  and encoded about 128 MiB. The bytes on the wire are unchanged. Streams of
  `subscribe`/`subscribe_revalidated` still encode per stream;
  `cargo rullst make:chat` now streams the room by channel name with
  `channel_revalidated`, so its streams share the encoding.
