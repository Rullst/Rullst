//! Which packages `bug-report` names: the released crates, not every
//! package whose name starts with `rullst-`.

#![allow(clippy::unwrap_used)]

use super::*;

#[test]
fn packages_that_only_share_the_prefix_are_left_out() {
    let lock = r#"
[[package]]
name = "rullst-acme-portal"
version = "0.3.1"

[[package]]
name = "rullst-core"
version = "13.1.0"
source = "registry+https://github.com/rust-lang/crates.io-index"

[[package]]
name = "rullst_tools"
version = "1.0.0"
"#;
    assert_eq!(collect_lockfile_versions(lock), vec!["rullst-core 13.1.0"]);
    let manifest = r#"
[dependencies]
rullst-acme-sdk = { version = "2", features = ["billing-internal"] }
portal = { package = "rullst-acme-portal", path = "../portal" }
rullst-studio = "13.1.0"
"#;
    assert_eq!(
        collect_manifest_crates(manifest),
        vec!["rullst-studio = \"13.1.0\""]
    );
}

#[test]
fn released_crates_follow_the_release_order_file() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/release-order.json");
    let order: Vec<String> = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(order, RELEASED_CRATES);
}
