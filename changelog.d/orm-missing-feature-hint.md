### Fixed

- A call to `save_to_redis`, `get_from_redis`, `increment_redis_field`,
  `remember` or `save_with_embedding` without the `redis` or `ai` feature of
  `rullst-orm` fails with an error that names the feature. The compiler said
  only that there is no such method.
