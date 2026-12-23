### Fixed

- With `[security] enable_pii_masking = true` (off by default), an edit form
  shows `a**@example.com` or `*********0123` instead of the stored e-mail
  address or long number, and saving it could store the asterisks over the
  real value. In Rullst Nexus this happened when an administrator edited part
  of a text that holds such a value, or when a client submitted the form as it
  was rendered; a masked number was then stored as `NULL`. Now a value that
  comes back as it was shown keeps the stored value, an edited value that
  still holds masked text is refused with `422`, as is a new record that holds
  it, a masked number is shown in a text input, and a masked record key in a
  link or a bulk selection is refused instead of being looked up. In textarea
  and JSON fields, what is left of a masked value is still stored if so much
  of it was deleted that it no longer looks masked. Without masking nothing
  changes.
- New `rullst::security::PiiMasking` request extension, present while the
  response is masked, whose `review(stored, submitted)` gives an application's
  own edit forms and JSON endpoints the same check (`MaskedInput`). The
  documentation of the setting now says that masking also changes edit forms
  and identifiers with 13 or more digits, among them about 2 % of random UUIDs
  and about 4 % of random 64-character hexadecimal tokens.
