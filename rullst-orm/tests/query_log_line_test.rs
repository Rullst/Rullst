//! The SQL debug line of a query, as a process prints it. The line comes
//! before the query, so no database is needed, whatever driver is built.

use rullst_orm::{Error, Orm};
use std::process::Command;

const CHILD: &str = "RULLST_TEST_QUERY_LOG_CHILD";

/// The process of the test below; does nothing in a normal run.
#[tokio::test]
async fn query_process() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    rullst_orm::schema::enable_query_log();
    let query = Orm::raw("UPDATE t SET n = ?").bind(1);
    assert!(matches!(query.execute().await, Err(Error::NotInitialized)));
}

#[test]
#[cfg_attr(miri, ignore)]
fn a_query_prints_its_debug_line() {
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["query_process", "--exact", "--nocapture"])
        .env(CHILD, "1")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    let line = "[SQL Debug] \"UPDATE t SET n = ?\" | Bindings: [1 parameter(s)]\n";
    assert!(output.status.success() && text.contains(line), "{text}");
}
