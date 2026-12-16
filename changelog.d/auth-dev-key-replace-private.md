### Fixed

- `rullst-auth`: when the development key file in the per-user state
  directory was unusable and had to be replaced, the new key was written into
  the existing file, which kept its permissions and followed a symbolic link.
  The key is now written to a new owner-only (`0600` on Unix) file in the
  same directory and moved into place, so a link is replaced rather than
  followed, a reader never sees a partly written key, and a process that
  finds another's key already published uses that key. Development and test
  only; present since 13.0.0.
