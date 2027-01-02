### Fixed

- **`make:oauth`:** with `ExistingAccountPolicy::LinkAndResetPassword`, which is
  not the default, a provider identity is linked only when the address stored on
  the account is exactly the one the provider verified. For code generated
  earlier, make the same change in `resolve_account` of
  `src/controllers/oauth/mod.rs`: return
  `AccountError::ExistingAccount` when `normalize_email(&existing.email) != email`.
- The CLI reference says that turning two-step verification on does not ask for
  the password again, and that neither a password reset nor linking a provider
  removes the factor.
