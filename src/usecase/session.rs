use std::sync::Arc;

use chrono::{Duration, Utc};
use serde_json::json;
use uuid::Uuid;

use crate::domain::errors::RepositoryError;
use crate::domain::repository::SessionRepository;
use crate::domain::session::Session;
use crate::domain::user::User;
use crate::infrastructure::logging::{Fields, Logger, fields};

/// Token acak 64 karakter heksadesimal untuk id sesi dan token CSRF.
fn new_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

/// SessionService mengatur siklus hidup sesi: sesi tamu, sesi pengguna, flash
/// message, dan intended URL (halaman yang dituju sebelum diarahkan ke login).
pub struct SessionService {
    sessions: Arc<dyn SessionRepository>,
    lifetime_secs: i64,
    remember_lifetime_secs: i64,
}

impl SessionService {
    pub fn new(
        sessions: Arc<dyn SessionRepository>,
        lifetime_secs: i64,
        remember_lifetime_secs: i64,
    ) -> Self {
        Self {
            sessions,
            lifetime_secs,
            remember_lifetime_secs,
        }
    }

    fn logger(&self, log: &Logger) -> Logger {
        log.named("session")
    }

    fn expiry_string(&self, remember: bool) -> String {
        let secs = if remember {
            self.remember_lifetime_secs
        } else {
            self.lifetime_secs
        };
        (Utc::now() + Duration::seconds(secs))
            .format("%Y-%m-%d %H:%M:%S")
            .to_string()
    }

    /// Umur cookie (detik) untuk opsi "ingat saya".
    pub fn remember_max_age(&self) -> i64 {
        self.remember_lifetime_secs
    }

    /// Membaca sesi yang belum kedaluwarsa beserta penggunanya (bila sesi
    /// milik pengguna yang sudah login).
    pub async fn resolve(
        &self,
        log: &Logger,
        session_id: &str,
    ) -> Result<Option<(Session, Option<User>)>, RepositoryError> {
        match self.sessions.find_with_user(session_id).await {
            Ok(found) => Ok(found),
            Err(err) => {
                self.logger(log)
                    .error("failed to load session", db_error_fields(&err));
                Err(err)
            }
        }
    }

    /// Membuat sesi baru untuk pengunjung yang belum login.
    pub async fn create_guest(&self, log: &Logger) -> Result<Session, RepositoryError> {
        let sess = Session {
            id: new_token(),
            user_id: None,
            csrf_token: new_token(),
            flash_success: None,
            intended_url: None,
            expires_at: self.expiry_string(false),
        };
        if let Err(err) = self.sessions.create(&sess).await {
            self.logger(log)
                .error("failed to create guest session", db_error_fields(&err));
            return Err(err);
        }
        Ok(sess)
    }

    /// Membuat sesi baru setelah login berhasil.
    pub async fn create_for_user(
        &self,
        log: &Logger,
        user_id: i64,
        remember: bool,
    ) -> Result<Session, RepositoryError> {
        let sess = Session {
            id: new_token(),
            user_id: Some(user_id),
            csrf_token: new_token(),
            flash_success: None,
            intended_url: None,
            expires_at: self.expiry_string(remember),
        };
        if let Err(err) = self.sessions.create(&sess).await {
            self.logger(log)
                .error("failed to create login session", db_error_fields(&err));
            return Err(err);
        }
        Ok(sess)
    }

    /// Menghapus sesi (dipakai saat logout dan regenerasi sesi).
    pub async fn delete(&self, log: &Logger, session_id: &str) -> Result<(), RepositoryError> {
        if let Err(err) = self.sessions.delete(session_id).await {
            self.logger(log)
                .error("failed to delete session", db_error_fields(&err));
            return Err(err);
        }
        Ok(())
    }

    /// Menyimpan pesan sukses yang tampil sekali pada halaman berikutnya.
    pub async fn set_flash(
        &self,
        log: &Logger,
        session_id: &str,
        message: &str,
    ) -> Result<(), RepositoryError> {
        if let Err(err) = self.sessions.set_flash(session_id, message).await {
            self.logger(log)
                .warn("failed to save flash message", db_error_fields(&err));
            return Err(err);
        }
        Ok(())
    }

    /// Membaca lalu menghapus pesan flash agar hanya tampil sekali.
    pub async fn take_flash(
        &self,
        log: &Logger,
        session_id: &str,
    ) -> Result<Option<String>, RepositoryError> {
        match self.sessions.take_flash(session_id).await {
            Ok(message) => Ok(message),
            Err(err) => {
                self.logger(log)
                    .warn("failed to read flash message", db_error_fields(&err));
                Err(err)
            }
        }
    }

    /// Menyimpan URL yang dituju pengguna sebelum diarahkan ke login.
    pub async fn set_intended(
        &self,
        log: &Logger,
        session_id: &str,
        url: &str,
    ) -> Result<(), RepositoryError> {
        if let Err(err) = self.sessions.set_intended(session_id, url).await {
            self.logger(log)
                .warn("failed to save intended url", db_error_fields(&err));
            return Err(err);
        }
        Ok(())
    }

    /// Membaca URL yang dituju sebelumnya (None bila tidak ada).
    pub async fn take_intended(
        &self,
        log: &Logger,
        session_id: &str,
    ) -> Result<Option<String>, RepositoryError> {
        match self.sessions.take_intended(session_id).await {
            Ok(url) => Ok(url),
            Err(err) => {
                self.logger(log)
                    .warn("failed to read intended url", db_error_fields(&err));
                Err(err)
            }
        }
    }
}

pub(crate) fn db_error_fields(err: &RepositoryError) -> Fields {
    fields([
        ("error_type", json!("db_error")),
        ("error_message", json!(err.0)),
    ])
}
