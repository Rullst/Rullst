### Changed

- `rullst-ai`: `RagPipeline` masks each retrieved document, cuts it to its
  context budget and then applies the guardrail to the part it includes,
  where it checked the whole document before cutting it. A threat in the
  part of a document that is never sent no longer rejects the query
  (`UnsafeContext`). The assembled prompt is checked as before: when it is
  longer than 64 KiB and any included passage holds an image, it is
  refused as `ContextRejected`.
