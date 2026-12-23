### Changed

- The WAF's text scan looks further only at the places where two bytes can
  start a signature, and the rules added under `[app] behavior = "13.1"` do
  no work under `"13.0"`. The verdicts do not change. On six hosted runners a
  request with 1 MiB of JSON took 18 to 25 % less time than before, and one
  with a small form between 8 % less and 2 % more under the 13.0 rules and 5
  to 11 % less under the 13.1 ones.
