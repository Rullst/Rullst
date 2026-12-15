### Fixed

- `rullst-auth`: when the development key file in the per-user state
  directory was unusable and had to be replaced, the new key was written into
  the existing file, which kept its permissions and followed a symbolic link.
  The file is now removed and created again, owner-only (`0600`) on Unix.
  Development and test only; present since 13.0.0.
