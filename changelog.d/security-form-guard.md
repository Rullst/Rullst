### Added

- `rullst-security`: `form_guard::FormGuard`, an opt-in check for public HTML
  forms (contact, waitlist, feedback) that receive automated messages. `issue`
  returns a time stamp signed for one named form, to put in a hidden field;
  `check` takes that field and a honeypot field and returns
  `FormCheck::Accepted`, `Suspicious` (honeypot filled, sent in under 3
  seconds, or a time stamp later than the server's clock), `Expired` (after 2
  hours) or `Invalid`. Both times are configurable. It uses no cookie,
  JavaScript, storage or other service, and it only reports: the application
  decides what to do with a message. A token can be sent again until it
  expires, so the route also needs a rate limit.
  `form_guard::contains_link` tells whether plain text contains a link. No
  default and no generated project uses either.
