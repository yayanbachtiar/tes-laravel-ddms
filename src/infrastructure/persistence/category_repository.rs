use async_trait::async_trait;

use super::db::{BindValue, Db, get_col};
use crate::domain::category::Category;
use crate::domain::errors::RepositoryError;
use crate::domain::repository::CategoryRepository;

/// Implementasi [`CategoryRepository`] berbasis SQL.
pub struct SqlCategoryRepository {
    db: Db,
}

impl SqlCategoryRepository {
    pub fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait]
impl CategoryRepository for SqlCategoryRepository {
    async fn list(&self) -> Result<Vec<Category>, RepositoryError> {
        let rows = self
            .db
            .fetch_all("SELECT id, name FROM categories ORDER BY name ASC", &[])
            .await?;

        let mut categories = Vec::with_capacity(rows.len());
        for row in &rows {
            categories.push(Category {
                id: get_col(row, "id")?,
                name: get_col(row, "name")?,
            });
        }
        Ok(categories)
    }

    async fn exists(&self, id: i64) -> Result<bool, RepositoryError> {
        let row = self
            .db
            .fetch_one(
                "SELECT COUNT(*) AS n FROM categories WHERE id = ?",
                &[BindValue::Int(id)],
            )
            .await?;
        let count: i64 = get_col(&row, "n")?;
        Ok(count > 0)
    }
}
