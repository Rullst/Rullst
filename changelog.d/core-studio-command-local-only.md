### Security

- **The Studio that `cargo rullst studio` serves answers only direct loopback
  requests**: a request whose `Host` or `Origin` is not a loopback name, that a
  proxy or tunnel forwarded, or that comes from another peer gets `403`. Open it
  as `localhost`, `127.0.0.1` or `[::1]`; custom host names and local proxies no
  longer work. The command also refuses to start in the staging and production
  environments, with an error that names the settings.
