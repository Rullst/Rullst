### Added
- **security**: Add distributed `RedisLoginGuard` (with `LoginGuardFailure`, `LoginGuardError`, and `RedisLoginGuardMode`) behind `rullst-security`'s `redis-rate-limit` feature (`security-redis` on the `rullst` facade), sharing atomic login failure windows and temporary jail bans across instances with `require_distributed()` startup checks.
