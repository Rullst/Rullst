### Changed
- **Performance (non-ORM database pools):** SQLx pools created outside `rullst_orm::Orm` now disable per-acquire pings (`test_before_acquire(false)`), and PostgreSQL/`Any` non-SQLite pools only ping an idle connection when it has been idle for at least 500 ms (matching `Orm`'s policy).
