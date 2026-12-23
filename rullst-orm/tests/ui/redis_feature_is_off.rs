use rullst_orm::Orm;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize, Orm)]
#[orm(table = "articles", full_row_save)]
struct Article {
    id: i32,
    body: String,
}

fn main() {
    let article = Article::default();
    let _ = article.save_to_redis();
    let _ = Article::get_from_redis(1);
    let _ = Article::query().remember(60);
}
