use async_trait::async_trait;

use super::db::{BindValue, Db, get_col};
use crate::domain::errors::RepositoryError;
use crate::domain::repository::UserRepository;
use crate::domain::user::User;

/// Implementasi [`UserRepository`] berbasis SQL (MySQL/SQLite lewat sqlx::Any).
pub struct SqlUserRepository {
    db: Db,
}

impl SqlUserRepository {
    pub fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait]
impl UserRepository for SqlUserRepository {
    async fn find_by_email(&self, email: &str) -> Result<Option<User>, RepositoryError> {
        let row = self
            .db
            .fetch_optional(
                "SELECT id, name, email, role, password FROM users WHERE lower(email) = lower(?) LIMIT 1",
                &[BindValue::Text(email.to_string())],
            )
            .await?;

        let Some(row) = row else {
            return Ok(None);
        };

        Ok(Some(User {
            id: get_col(&row, "id")?,
            name: get_col(&row, "name")?,
            email: get_col(&row, "email")?,
            role: get_col(&row, "role")?,
            password_hash: get_col(&row, "password")?,
        }))
    }

    async fn count(&self) -> Result<i64, RepositoryError> {
        let row = self
            .db
            .fetch_one("SELECT COUNT(*) AS n FROM users", &[])
            .await?;
        get_col(&row, "n")
    }
}
