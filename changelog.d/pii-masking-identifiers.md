### Fixed

- PII masking (`[security] enable_pii_masking`, `mask_pii` and the prompt
  masking of `rullst-ai`) no longer takes the digits of an identifier for a
  card number. It changed about 2 % of random UUIDs, 4 % of 64-character
  hexadecimal tokens, 6 % of URLs signed with both, some hashed static file
  names and three icons of the UI kit's `alert`, so links, tokens and drawings
  broke. UUIDs, hexadecimal hashes and tokens, the server's hashed file names
  and the coordinates of SVG shapes are now left unchanged, and a card number
  next to one is masked on its own. Card numbers and other runs of 13 or more
  digits are masked as before in every other place, whether or not they pass a
  check digit test. The exact rules, the few short hexadecimal keys that can
  still change, and the forms in which a card number is not recognized, are in
  [masked edit forms and identifiers](docs/src/security-layers.md#masked-edit-forms-and-identifiers).
- PII masking hides every digit but the last four of a run of digits longer
  than 19, such as a card number followed by a date or by another card number.
  Before, only the last 19 digits of such a run were considered.
