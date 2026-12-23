use rullst_orm::Orm;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize, Orm)]
#[orm(table = "articles", full_row_save)]
struct Article {
    id: i32,
    body: String,
    #[orm(embedding_for = "body")]
    embedding: Option<String>,
}

fn main() {
    let mut article = Article::default();
    let _ = article.save_with_embedding(&());
}
