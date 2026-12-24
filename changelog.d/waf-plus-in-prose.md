### Fixed

- **Core WAF with `behavior = "13.1"`: ordinary phrases with a plus sign in
  parentheses pass in a form.** "Our benchmark (C++ and Rust)" and "the
  benchmark (CPU + GPU)" were refused in a browser form and in a query string,
  while the same words with "and", "&", "/" or "-" passed. A `+` is now read as
  prose where no database could run the call. "sleep (5 + 0)" stays refused,
  and so does "sleep (rest + recovery)", which reads like a sum of two columns.
