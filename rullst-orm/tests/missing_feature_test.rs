//! The compile errors for derived methods whose Cargo feature is off. One
//! backend is enough: the messages do not depend on it.
#![cfg(all(feature = "strict-sqlite", not(any(feature = "redis", feature = "ai"))))]

use rullst_orm::Orm;
use serde::{Deserialize, Serialize};

#[test]
#[cfg_attr(miri, ignore)]
fn ui() {
    let cases = trybuild::TestCases::new();
    cases.compile_fail("tests/ui/*.rs");
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Orm)]
#[orm(table = "articles", full_row_save)]
struct Article {
    id: i32,
    body: String,
}

/// An application without the feature may have methods of these names.
impl Article {
    fn save_to_redis(&self) -> &str {
        &self.body
    }

    fn save_with_embedding(&mut self, prefix: &str) -> String {
        format!("{prefix}{}", self.body)
    }
}

#[test]
fn an_applications_own_methods_of_the_same_names_are_not_affected() {
    let mut article = Article {
        id: 1,
        body: "text".to_string(),
    };
    assert_eq!(article.save_to_redis(), "text");
    assert_eq!(article.save_with_embedding("own "), "own text");
}
