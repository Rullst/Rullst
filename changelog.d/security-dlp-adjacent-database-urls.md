### Fixed

- `rullst-security`: response DLP left the password of a database URL
  unmasked when the URL began right after another database URL that has no
  password, with nothing but its host and a `:` in between, as in
  `redis://a:6379,redis://user:secret@b:6379` or `redis://redis://u:p@h`. The
  scan resumed after the `:` of the second `://` and never saw that URL; it
  now resumes inside the first authority. The pass is still linear.
