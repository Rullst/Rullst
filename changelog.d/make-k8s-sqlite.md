### Fixed

- **`make:k8s`:** the command warns when the project uses SQLite, because the
  manifests start two replicas without a volume, and says what to change.
- **`make:privacy`:** `PRIVACY.md` says how to initialize the consent store for
  the generated container image.
