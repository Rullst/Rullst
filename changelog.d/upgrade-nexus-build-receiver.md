### Fixed

- `V13-NEXUS-INFALLIBLE-BUILD-REMOVED` reported any `.build()` or
  `.into_router()` without arguments in a file that mentioned Nexus, such as a
  Tokio runtime builder. It now reports only a call whose receiver is a Nexus
  builder: a chain that starts at `Nexus::…(..)` or `NexusBuilder::…(..)`, or
  a name the same function binds to one or types as `Nexus` ([#1015](https://github.com/Rullst/Rullst/issues/1015)).
