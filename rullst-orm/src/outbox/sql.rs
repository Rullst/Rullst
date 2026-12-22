//! SQL statements of the durable outbox, per dialect.

pub(super) const POSTGRES_TABLE: &str = "CREATE TABLE IF NOT EXISTS rullst_outbox (id BIGSERIAL PRIMARY KEY, stream VARCHAR(128) NOT NULL, event_key VARCHAR(128) NOT NULL, event_kind VARCHAR(128) NOT NULL, payload_json TEXT NOT NULL, status VARCHAR(16) NOT NULL, attempts INTEGER NOT NULL, claimed_by VARCHAR(128) NOT NULL, claim_key VARCHAR(128) NOT NULL, claim_expires_at_epoch BIGINT NOT NULL, last_error VARCHAR(512) NOT NULL, available_at_epoch BIGINT NOT NULL, created_at_epoch BIGINT NOT NULL, delivered_at_epoch BIGINT, insert_token VARCHAR(32) NOT NULL, UNIQUE (stream, event_key))";
// MySQL/MariaDB default collations fold case; keys are case-sensitive ASCII.
pub(super) const MYSQL_TABLE: &str = "CREATE TABLE IF NOT EXISTS rullst_outbox (id BIGINT AUTO_INCREMENT PRIMARY KEY, stream VARCHAR(128) CHARACTER SET ascii COLLATE ascii_bin NOT NULL, event_key VARCHAR(128) CHARACTER SET ascii COLLATE ascii_bin NOT NULL, event_kind VARCHAR(128) NOT NULL, payload_json LONGTEXT NOT NULL, status VARCHAR(16) NOT NULL, attempts INT NOT NULL, claimed_by VARCHAR(128) NOT NULL, claim_key VARCHAR(128) CHARACTER SET ascii COLLATE ascii_bin NOT NULL, claim_expires_at_epoch BIGINT NOT NULL, last_error VARCHAR(512) NOT NULL, available_at_epoch BIGINT NOT NULL, created_at_epoch BIGINT NOT NULL, delivered_at_epoch BIGINT NULL, insert_token VARCHAR(32) NOT NULL, UNIQUE KEY rullst_outbox_stream_event_unique (stream, event_key), INDEX rullst_outbox_delivery_idx (stream, status, available_at_epoch, claim_expires_at_epoch, id), INDEX rullst_outbox_claim_idx (stream, status, id), INDEX rullst_outbox_attempts_idx (stream, status, attempts))";
pub(super) const MYSQL_KEY_COLLATION_CHECK: &str = "SELECT COUNT(*) FROM information_schema.COLUMNS WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'rullst_outbox' AND COLUMN_NAME IN ('stream', 'event_key', 'claim_key') AND (COLLATION_NAME IS NULL OR COLLATION_NAME <> 'ascii_bin')";
pub(super) const MYSQL_KEY_COLLATION_UPGRADE: &str = "ALTER TABLE rullst_outbox MODIFY stream VARCHAR(128) CHARACTER SET ascii COLLATE ascii_bin NOT NULL, MODIFY event_key VARCHAR(128) CHARACTER SET ascii COLLATE ascii_bin NOT NULL, MODIFY claim_key VARCHAR(128) CHARACTER SET ascii COLLATE ascii_bin NOT NULL";
pub(super) const SQLITE_TABLE: &str = "CREATE TABLE IF NOT EXISTS rullst_outbox (id INTEGER PRIMARY KEY AUTOINCREMENT, stream TEXT NOT NULL, event_key TEXT NOT NULL, event_kind TEXT NOT NULL, payload_json TEXT NOT NULL, status TEXT NOT NULL, attempts INTEGER NOT NULL, claimed_by TEXT NOT NULL, claim_key TEXT NOT NULL, claim_expires_at_epoch BIGINT NOT NULL, last_error TEXT NOT NULL, available_at_epoch BIGINT NOT NULL, created_at_epoch BIGINT NOT NULL, delivered_at_epoch BIGINT, insert_token TEXT NOT NULL, UNIQUE (stream, event_key))";

// PostgreSQL returns the id of the row it inserted, so only a conflict needs
// the select below. A trigger may change, move or delete the row before or
// after the insert, so the insert returns the id only for an ordinary table
// without triggers; else it returns NULL and the select decides. A partitioned
// table or a view always takes the select: its triggers can belong to another
// table. (On SQLite, RETURNING costs more than the select for a large payload.)
pub(super) const POSTGRES_INSERT: &str = "INSERT INTO rullst_outbox (stream, event_key, event_kind, payload_json, status, attempts, claimed_by, claim_expires_at_epoch, last_error, available_at_epoch, created_at_epoch, insert_token, claim_key) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, '') ON CONFLICT (stream, event_key) DO NOTHING RETURNING CASE WHEN EXISTS (SELECT 1 FROM pg_catalog.pg_class WHERE oid = 'rullst_outbox'::pg_catalog.regclass AND relkind = 'r' AND NOT relhastriggers) THEN id END";
pub(super) const MYSQL_INSERT: &str = "INSERT INTO rullst_outbox (stream, event_key, event_kind, payload_json, status, attempts, claimed_by, claim_expires_at_epoch, last_error, available_at_epoch, created_at_epoch, insert_token, claim_key) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, '') ON DUPLICATE KEY UPDATE id = LAST_INSERT_ID(id)";
pub(super) const SQLITE_INSERT: &str = "INSERT INTO rullst_outbox (stream, event_key, event_kind, payload_json, status, attempts, claimed_by, claim_expires_at_epoch, last_error, available_at_epoch, created_at_epoch, insert_token, claim_key) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, '') ON CONFLICT (stream, event_key) DO NOTHING";

pub(super) const POSTGRES_ENQUEUED_SELECT: &str = "SELECT id, event_kind, payload_json, insert_token FROM rullst_outbox WHERE stream = $1 AND event_key = $2";
// InnoDB's default REPEATABLE READ serves a plain SELECT from the snapshot of
// the caller's first read, which misses a key committed later by a concurrent
// enqueue. A locking read returns the latest committed row, which the
// preceding upsert has already locked.
pub(super) const MYSQL_ENQUEUED_SELECT: &str = "SELECT id, event_kind, payload_json, insert_token FROM rullst_outbox WHERE stream = ? AND event_key = ? FOR UPDATE";
pub(super) const SQLITE_ENQUEUED_SELECT: &str = "SELECT id, event_kind, payload_json, insert_token FROM rullst_outbox WHERE stream = ? AND event_key = ?";

// The claim indexes `Outbox::install` adds since 13.1.0. Each claim statement
// below fixes `stream` and `status`, so a claim reads only rows of one status
// (never the delivered history) and finds its candidate in `id` order.
pub(super) const CLAIM_INDEXES: [&str; 2] = [
    "CREATE INDEX IF NOT EXISTS rullst_outbox_claim_idx ON rullst_outbox (stream, status, id)",
    "CREATE INDEX IF NOT EXISTS rullst_outbox_attempts_idx ON rullst_outbox (stream, status, attempts)",
];
// MySQL has no `CREATE INDEX IF NOT EXISTS`: `install` looks the name up first.
pub(super) const MYSQL_CLAIM_INDEXES: [(&str, &str); 2] = [
    (
        "rullst_outbox_claim_idx",
        "CREATE INDEX rullst_outbox_claim_idx ON rullst_outbox (stream, status, id)",
    ),
    (
        "rullst_outbox_attempts_idx",
        "CREATE INDEX rullst_outbox_attempts_idx ON rullst_outbox (stream, status, attempts)",
    ),
];
pub(super) const MYSQL_INDEX_NAMES: &str = "SELECT DISTINCT INDEX_NAME FROM information_schema.STATISTICS WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'rullst_outbox'";

// Dead-letters exhausted rows: pending ones, then those whose lease expired.
pub(super) const POSTGRES_EXHAUST_PENDING: &str = "UPDATE rullst_outbox SET status = $1, claimed_by = $2, claim_key = $3, claim_expires_at_epoch = $4, last_error = $5 WHERE stream = $6 AND status = $7 AND attempts >= $8";
pub(super) const PORTABLE_EXHAUST_PENDING: &str = "UPDATE rullst_outbox SET status = ?, claimed_by = ?, claim_key = ?, claim_expires_at_epoch = ?, last_error = ? WHERE stream = ? AND status = ? AND attempts >= ?";
pub(super) const POSTGRES_EXHAUST_EXPIRED: &str = "UPDATE rullst_outbox SET status = $1, claimed_by = $2, claim_key = $3, claim_expires_at_epoch = $4, last_error = $5 WHERE stream = $6 AND status = $7 AND attempts >= $8 AND claim_expires_at_epoch <= $9";
pub(super) const PORTABLE_EXHAUST_EXPIRED: &str = "UPDATE rullst_outbox SET status = ?, claimed_by = ?, claim_key = ?, claim_expires_at_epoch = ?, last_error = ? WHERE stream = ? AND status = ? AND attempts >= ? AND claim_expires_at_epoch <= ?";
// The lowest-id lease-expired row, then the lowest-id available pending row
// up to it (`id <= bound`, where the bound row is `processing` and so never
// matches); the claim takes the smaller of the two.
//
// `status` is fixed by a range on one literal and sorted on, so `ORDER BY
// status, id` is `ORDER BY id`. Written as `status = ?` with `ORDER BY id`,
// the primary key also yields that order, and PostgreSQL's generic plan and
// MySQL pick it whenever many rows are pending: the scan then starts at the
// oldest id and reads the delivered history before the first pending row. A
// status range is not reduced to a constant, so only `rullst_outbox_claim_idx`
// `(stream, status, id)` returns rows in this order.
//
// MySQL cannot estimate the rows of an index range bound to a statement
// parameter, so it still prefers the primary key; the optimizer hint names
// the claim index. MySQL ignores a hint whose index does not exist (with a
// warning), and MariaDB ignores the hint syntax.
pub(super) const POSTGRES_EXPIRED_CANDIDATE: &str = "SELECT id FROM rullst_outbox WHERE stream = $1 AND status >= 'processing' AND status <= 'processing' AND claim_expires_at_epoch <= $2 AND attempts < $3 ORDER BY status, id LIMIT 1 FOR UPDATE SKIP LOCKED";
pub(super) const MYSQL_EXPIRED_CANDIDATE: &str = "SELECT /*+ INDEX(rullst_outbox rullst_outbox_claim_idx) */ id FROM rullst_outbox WHERE stream = ? AND status >= 'processing' AND status <= 'processing' AND claim_expires_at_epoch <= ? AND attempts < ? ORDER BY status, id LIMIT 1 FOR UPDATE SKIP LOCKED";
pub(super) const SQLITE_EXPIRED_CANDIDATE: &str = "SELECT id FROM rullst_outbox WHERE stream = ? AND status >= 'processing' AND status <= 'processing' AND claim_expires_at_epoch <= ? AND attempts < ? ORDER BY status, id LIMIT 1";
pub(super) const POSTGRES_PENDING_CANDIDATE: &str = "SELECT id FROM rullst_outbox WHERE stream = $1 AND status >= 'pending' AND status <= 'pending' AND available_at_epoch <= $2 AND attempts < $3 AND id <= $4 ORDER BY status, id LIMIT 1 FOR UPDATE SKIP LOCKED";
pub(super) const MYSQL_PENDING_CANDIDATE: &str = "SELECT /*+ INDEX(rullst_outbox rullst_outbox_claim_idx) */ id FROM rullst_outbox WHERE stream = ? AND status >= 'pending' AND status <= 'pending' AND available_at_epoch <= ? AND attempts < ? AND id <= ? ORDER BY status, id LIMIT 1 FOR UPDATE SKIP LOCKED";
pub(super) const SQLITE_PENDING_CANDIDATE: &str = "SELECT id FROM rullst_outbox WHERE stream = ? AND status >= 'pending' AND status <= 'pending' AND available_at_epoch <= ? AND attempts < ? AND id <= ? ORDER BY status, id LIMIT 1";
pub(super) const POSTGRES_CLAIM_UPDATE: &str = "UPDATE rullst_outbox SET status = $1, attempts = attempts + 1, claimed_by = $2, claim_key = $3, claim_expires_at_epoch = $4, last_error = $5 WHERE id = $6 AND stream = $7 AND ((status = $8 AND available_at_epoch <= $9) OR (status = $10 AND claim_expires_at_epoch <= $11)) AND attempts < $12";
pub(super) const PORTABLE_CLAIM_UPDATE: &str = "UPDATE rullst_outbox SET status = ?, attempts = attempts + 1, claimed_by = ?, claim_key = ?, claim_expires_at_epoch = ?, last_error = ? WHERE id = ? AND stream = ? AND ((status = ? AND available_at_epoch <= ?) OR (status = ? AND claim_expires_at_epoch <= ?)) AND attempts < ?";
pub(super) const POSTGRES_CLAIM_FETCH: &str = "SELECT id, stream, event_key, event_kind, payload_json, attempts, claim_key, claim_expires_at_epoch FROM rullst_outbox WHERE id = $1 AND stream = $2 AND status = $3 AND claim_key = $4";
pub(super) const PORTABLE_CLAIM_FETCH: &str = "SELECT id, stream, event_key, event_kind, payload_json, attempts, claim_key, claim_expires_at_epoch FROM rullst_outbox WHERE id = ? AND stream = ? AND status = ? AND claim_key = ?";
/// The statements of one claim transaction for a driver.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct ClaimStatements {
    pub(super) exhaust_pending: &'static str,
    pub(super) exhaust_expired: &'static str,
    pub(super) expired_candidate: &'static str,
    pub(super) pending_candidate: &'static str,
    pub(super) update: &'static str,
    pub(super) fetch: &'static str,
}

pub(super) fn claim_statements(driver: &str) -> ClaimStatements {
    match driver {
        "postgres" => ClaimStatements {
            exhaust_pending: POSTGRES_EXHAUST_PENDING,
            exhaust_expired: POSTGRES_EXHAUST_EXPIRED,
            expired_candidate: POSTGRES_EXPIRED_CANDIDATE,
            pending_candidate: POSTGRES_PENDING_CANDIDATE,
            update: POSTGRES_CLAIM_UPDATE,
            fetch: POSTGRES_CLAIM_FETCH,
        },
        "mysql" => ClaimStatements {
            exhaust_pending: PORTABLE_EXHAUST_PENDING,
            exhaust_expired: PORTABLE_EXHAUST_EXPIRED,
            expired_candidate: MYSQL_EXPIRED_CANDIDATE,
            pending_candidate: MYSQL_PENDING_CANDIDATE,
            update: PORTABLE_CLAIM_UPDATE,
            fetch: PORTABLE_CLAIM_FETCH,
        },
        _ => ClaimStatements {
            exhaust_pending: PORTABLE_EXHAUST_PENDING,
            exhaust_expired: PORTABLE_EXHAUST_EXPIRED,
            expired_candidate: SQLITE_EXPIRED_CANDIDATE,
            pending_candidate: SQLITE_PENDING_CANDIDATE,
            update: PORTABLE_CLAIM_UPDATE,
            fetch: PORTABLE_CLAIM_FETCH,
        },
    }
}

/// The MySQL claim indexes missing from `existing`, the index names of the
/// table.
pub(super) fn missing_mysql_claim_indexes(
    existing: &[String],
) -> impl Iterator<Item = &'static str> + '_ {
    MYSQL_CLAIM_INDEXES
        .into_iter()
        .filter(|(name, _)| !existing.iter().any(|index| index == name))
        .map(|(_, create)| create)
}

pub(super) const POSTGRES_ACK: &str = "UPDATE rullst_outbox SET status = $1, claimed_by = $2, claim_key = $3, claim_expires_at_epoch = $4, delivered_at_epoch = $5 WHERE id = $6 AND status = $7 AND claim_key = $8 AND claim_expires_at_epoch > $9";
pub(super) const PORTABLE_ACK: &str = "UPDATE rullst_outbox SET status = ?, claimed_by = ?, claim_key = ?, claim_expires_at_epoch = ?, delivered_at_epoch = ? WHERE id = ? AND status = ? AND claim_key = ? AND claim_expires_at_epoch > ?";
pub(super) const POSTGRES_FAIL: &str = "UPDATE rullst_outbox SET status = CASE WHEN attempts >= $1 THEN $2 ELSE $3 END, available_at_epoch = $4, claimed_by = $5, claim_key = $6, claim_expires_at_epoch = $7, last_error = $8 WHERE id = $9 AND status = $10 AND claim_key = $11 AND claim_expires_at_epoch > $12";
pub(super) const PORTABLE_FAIL: &str = "UPDATE rullst_outbox SET status = CASE WHEN attempts >= ? THEN ? ELSE ? END, available_at_epoch = ?, claimed_by = ?, claim_key = ?, claim_expires_at_epoch = ?, last_error = ? WHERE id = ? AND status = ? AND claim_key = ? AND claim_expires_at_epoch > ?";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mysql_outbox_keys_compare_case_sensitively() {
        for column in ["stream", "event_key", "claim_key"] {
            let declaration =
                format!("{column} VARCHAR(128) CHARACTER SET ascii COLLATE ascii_bin NOT NULL");
            assert!(MYSQL_TABLE.contains(&declaration), "{column} table DDL");
            assert!(
                MYSQL_KEY_COLLATION_UPGRADE.contains(&format!("MODIFY {declaration}")),
                "{column} upgrade DDL"
            );
        }
    }

    #[test]
    fn each_driver_gets_its_own_claim_statements() {
        let postgres = claim_statements("postgres");
        let mysql = claim_statements("mysql");
        let sqlite = claim_statements("sqlite");
        assert_eq!(postgres.pending_candidate, POSTGRES_PENDING_CANDIDATE);
        assert_eq!(postgres.expired_candidate, POSTGRES_EXPIRED_CANDIDATE);
        assert_eq!(postgres.exhaust_pending, POSTGRES_EXHAUST_PENDING);
        assert_eq!(postgres.exhaust_expired, POSTGRES_EXHAUST_EXPIRED);
        assert_eq!(postgres.update, POSTGRES_CLAIM_UPDATE);
        assert_eq!(postgres.fetch, POSTGRES_CLAIM_FETCH);
        assert_eq!(mysql.pending_candidate, MYSQL_PENDING_CANDIDATE);
        assert_eq!(mysql.expired_candidate, MYSQL_EXPIRED_CANDIDATE);
        assert_eq!(sqlite.pending_candidate, SQLITE_PENDING_CANDIDATE);
        assert_eq!(sqlite.expired_candidate, SQLITE_EXPIRED_CANDIDATE);
        for portable in [&mysql, &sqlite] {
            assert_eq!(portable.exhaust_pending, PORTABLE_EXHAUST_PENDING);
            assert_eq!(portable.exhaust_expired, PORTABLE_EXHAUST_EXPIRED);
            assert_eq!(portable.update, PORTABLE_CLAIM_UPDATE);
            assert_eq!(portable.fetch, PORTABLE_CLAIM_FETCH);
        }
        // PostgreSQL and MySQL skip rows a concurrent claim locked; MySQL
        // names the claim index.
        for locking in [&postgres, &mysql] {
            assert!(
                locking
                    .pending_candidate
                    .ends_with("FOR UPDATE SKIP LOCKED")
            );
            assert!(
                locking
                    .expired_candidate
                    .ends_with("FOR UPDATE SKIP LOCKED")
            );
        }
        assert!(
            mysql
                .pending_candidate
                .contains("INDEX(rullst_outbox rullst_outbox_claim_idx)")
        );
        assert!(!sqlite.pending_candidate.contains("FOR UPDATE"));
        assert_eq!(claim_statements("any-other"), sqlite);
    }

    #[test]
    fn mysql_adds_only_the_missing_claim_indexes() {
        let names = |existing: &[&str]| {
            let existing: Vec<String> = existing.iter().map(ToString::to_string).collect();
            missing_mysql_claim_indexes(&existing).collect::<Vec<_>>()
        };
        assert_eq!(
            names(&["PRIMARY"]),
            [MYSQL_CLAIM_INDEXES[0].1, MYSQL_CLAIM_INDEXES[1].1]
        );
        assert_eq!(
            names(&["rullst_outbox_claim_idx"]),
            [MYSQL_CLAIM_INDEXES[1].1]
        );
        assert!(names(&["rullst_outbox_claim_idx", "rullst_outbox_attempts_idx"]).is_empty());
    }

    #[test]
    fn mysql_creates_the_claim_indexes_it_checks_for() {
        for (name, create) in MYSQL_CLAIM_INDEXES {
            assert!(MYSQL_TABLE.contains(&format!("INDEX {name} (")), "{name}");
            assert!(create.starts_with(&format!("CREATE INDEX {name} ON")));
            assert!(CLAIM_INDEXES.iter().any(|portable| portable.contains(name)));
        }
    }

    /// Without `ANALYZE` (an application database's usual state), SQLite
    /// serves each claim statement from a claim index: the candidates in
    /// index order without a sort, the dead-letter sweeps by attempts.
    #[cfg(any(feature = "drivers-all", feature = "strict-sqlite"))]
    #[tokio::test]
    async fn sqlite_claim_statements_use_the_claim_indexes() {
        use sqlx::Connection;

        let mut connection = sqlx::SqliteConnection::connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::query(SQLITE_TABLE)
            .execute(&mut connection)
            .await
            .unwrap();
        sqlx::query(
            "CREATE INDEX rullst_outbox_delivery_idx ON rullst_outbox (stream, status, available_at_epoch, claim_expires_at_epoch, id)",
        )
        .execute(&mut connection)
        .await
        .unwrap();
        for create in CLAIM_INDEXES {
            sqlx::query(create).execute(&mut connection).await.unwrap();
        }
        async fn plan(
            connection: &mut sqlx::SqliteConnection,
            sql: &'static str,
            binds: usize,
        ) -> String {
            let explain = format!("EXPLAIN QUERY PLAN {sql}");
            let mut query =
                sqlx::query_as::<_, (i64, i64, i64, String)>(sqlx::AssertSqlSafe(explain));
            for _ in 0..binds {
                query = query.bind(1_i64);
            }
            let rows = query.fetch_all(connection).await.unwrap();
            rows.into_iter()
                .map(|row| row.3)
                .collect::<Vec<_>>()
                .join("; ")
        }
        for (sql, binds) in [(SQLITE_PENDING_CANDIDATE, 4), (SQLITE_EXPIRED_CANDIDATE, 3)] {
            let plan = plan(&mut connection, sql, binds).await;
            assert!(plan.contains("rullst_outbox_claim_idx"), "{plan}");
            assert!(!plan.contains("TEMP B-TREE"), "{plan}");
        }
        for (sql, binds) in [(PORTABLE_EXHAUST_PENDING, 8), (PORTABLE_EXHAUST_EXPIRED, 9)] {
            let plan = plan(&mut connection, sql, binds).await;
            assert!(plan.contains("rullst_outbox_attempts_idx"), "{plan}");
        }
    }
}
