### Security

- `rullst-connect` refuses an ID token whose `nbf` is more than 60 seconds
  ahead of the clock (the leeway of `exp` and `iat`; a token without `nbf` is
  accepted as before) or whose `iss` is an array instead of one string.
