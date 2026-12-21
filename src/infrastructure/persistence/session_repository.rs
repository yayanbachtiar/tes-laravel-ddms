use async_trait::async_trait;

use super::db::{BindValue, Db, get_col, now_string, repo_err};
use crate::domain::errors::RepositoryError;
use crate::domain::repository::SessionRepository;
use crate::domain::session::Session;
use crate::domain::user::User;

/// Implementasi [`SessionRepository`] berbasis SQL.
pub struct SqlSessionRepository {
    db: Db,
}

impl SqlSessionRepository {
    pub fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait]
impl SessionRepository for SqlSessionRepository {
    async fn create(&self, sess: &Session) -> Result<(), RepositoryError> {
        sqlx::query(
            "INSERT INTO sessions (id, user_id, csrf_token, flash_success, intended_url, created_at, expires_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&sess.id)
        .bind(sess.user_id)
        .bind(&sess.csrf_token)
        .bind(&sess.flash_success)
        .bind(&sess.intended_url)
        .bind(now_string())
        .bind(&sess.expires_at)
        .execute(&self.db.pool)
        .await
        .map_err(repo_err)?;
        Ok(())
    }

    /// Mengambil sesi yang belum kedaluwarsa beserta penggunanya (bila sesi
    /// milik pengguna yang sudah login).
    async fn find_with_user(
        &self,
        id: &str,
    ) -> Result<Option<(Session, Option<User>)>, RepositoryError> {
        let row = self
            .db
            .fetch_optional(
                "SELECT s.id AS s_id, s.user_id AS s_user_id, s.csrf_token AS s_csrf,
                        s.flash_success AS s_flash, s.intended_url AS s_intended, s.expires_at AS s_expires,
                        u.id AS u_id, u.name AS u_name, u.email AS u_email, u.role AS u_role, u.password AS u_password
                 FROM sessions s LEFT JOIN users u ON u.id = s.user_id
                 WHERE s.id = ? AND s.expires_at > ?",
                &[
                    BindValue::Text(id.to_string()),
                    BindValue::Text(now_string()),
                ],
            )
            .await?;

        let Some(row) = row else {
            return Ok(None);
        };

        let sess = Session {
            id: get_col(&row, "s_id")?,
            user_id: get_col(&row, "s_user_id")?,
            csrf_token: get_col(&row, "s_csrf")?,
            flash_success: get_col(&row, "s_flash")?,
            intended_url: get_col(&row, "s_intended")?,
            expires_at: get_col(&row, "s_expires")?,
        };

        let user = match get_col::<Option<i64>>(&row, "u_id")? {
            Some(uid) => Some(User {
                id: uid,
                name: get_col(&row, "u_name")?,
                email: get_col(&row, "u_email")?,
                role: get_col(&row, "u_role")?,
                password_hash: get_col(&row, "u_password")?,
            }),
            None => None,
        };

        Ok(Some((sess, user)))
    }

    async fn delete(&self, id: &str) -> Result<(), RepositoryError> {
        sqlx::query("DELETE FROM sessions WHERE id = ?")
            .bind(id)
            .execute(&self.db.pool)
            .await
            .map_err(repo_err)?;
        Ok(())
    }

    async fn set_flash(&self, id: &str, message: &str) -> Result<(), RepositoryError> {
        sqlx::query("UPDATE sessions SET flash_success = ? WHERE id = ?")
            .bind(message)
            .bind(id)
            .execute(&self.db.pool)
            .await
            .map_err(repo_err)?;
        Ok(())
    }

    /// Membaca pesan flash lalu menghapusnya agar hanya tampil sekali.
    async fn take_flash(&self, id: &str) -> Result<Option<String>, RepositoryError> {
        let row = self
            .db
            .fetch_optional(
                "SELECT flash_success FROM sessions WHERE id = ?",
                &[BindValue::Text(id.to_string())],
            )
            .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let message: Option<String> = get_col(&row, "flash_success")?;
        match message {
            Some(msg) if !msg.is_empty() => {
                sqlx::query("UPDATE sessions SET flash_success = NULL WHERE id = ?")
                    .bind(id)
                    .execute(&self.db.pool)
                    .await
                    .map_err(repo_err)?;
                Ok(Some(msg))
            }
            _ => Ok(None),
        }
    }

    async fn set_intended(&self, id: &str, url: &str) -> Result<(), RepositoryError> {
        sqlx::query("UPDATE sessions SET intended_url = ? WHERE id = ?")
            .bind(url)
            .bind(id)
            .execute(&self.db.pool)
            .await
            .map_err(repo_err)?;
        Ok(())
    }

    async fn take_intended(&self, id: &str) -> Result<Option<String>, RepositoryError> {
        let row = self
            .db
            .fetch_optional(
                "SELECT intended_url FROM sessions WHERE id = ?",
                &[BindValue::Text(id.to_string())],
            )
            .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let url: Option<String> = get_col(&row, "intended_url")?;
        Ok(url.filter(|u| !u.is_empty()))
    }
}
