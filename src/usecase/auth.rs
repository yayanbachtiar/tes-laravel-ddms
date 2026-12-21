use std::sync::Arc;

use serde_json::json;

use super::ports::PasswordHasher;
use super::session::{SessionService, db_error_fields};
use crate::domain::email::is_valid_email;
use crate::domain::errors::{FieldErrors, UseCaseError};
use crate::domain::repository::UserRepository;
use crate::domain::session::Session;
use crate::domain::user::User;
use crate::infrastructure::logging::{Fields, Logger, fields};

/// Data mentah form login.
#[derive(Debug, Clone, Default)]
pub struct LoginInput {
    pub email: String,
    pub password: String,
    pub remember: bool,
    pub old_session_id: Option<String>,
}

/// Hasil login yang berhasil.
pub struct LoginResult {
    pub session: Session,
    pub user: User,
    pub intended_url: Option<String>,
    pub remember: bool,
}

/// AuthService menangani login dan logout pengguna.
pub struct AuthService {
    users: Arc<dyn UserRepository>,
    sessions: Arc<SessionService>,
    hasher: Arc<dyn PasswordHasher>,
}

impl AuthService {
    pub fn new(
        users: Arc<dyn UserRepository>,
        sessions: Arc<SessionService>,
        hasher: Arc<dyn PasswordHasher>,
    ) -> Self {
        Self {
            users,
            sessions,
            hasher,
        }
    }

    fn logger(&self, log: &Logger) -> Logger {
        log.named("auth")
    }

    /// Memvalidasi kredensial, membuat sesi baru, dan mengembalikan sesi
    /// beserta pengguna. Kegagalan validasi/kredensial dikembalikan sebagai
    /// [`UseCaseError::Validation`]; kegagalan database sebagai
    /// [`UseCaseError::Repository`].
    pub async fn login(
        &self,
        log: &Logger,
        input: LoginInput,
    ) -> Result<LoginResult, UseCaseError> {
        let logger = self.logger(log);
        let email = input.email.trim().to_string();

        let mut errs = FieldErrors::new();
        if email.is_empty() {
            errs.insert("email", "Email wajib diisi.");
        } else if !is_valid_email(&email) {
            errs.insert("email", "Format email tidak valid.");
        }
        if input.password.is_empty() {
            errs.insert("password", "Password wajib diisi.");
        }
        if !errs.is_empty() {
            logger.warn(
                "login failed",
                login_failure_fields(&email, "validation_failed", Some(&errs)),
            );
            return Err(UseCaseError::Validation(errs));
        }

        let user = match self.users.find_by_email(&email).await {
            Ok(user) => user,
            Err(err) => {
                let mut f = db_error_fields(&err);
                f.insert("event_action".into(), json!("auth.login"));
                f.insert("event_outcome".into(), json!("failure"));
                f.insert("email".into(), json!(email));
                logger.error("failed to find user during login", f);
                return Err(UseCaseError::Repository(err));
            }
        };

        let Some(user) = user.filter(|u| self.hasher.verify(&input.password, &u.password_hash))
        else {
            logger.warn(
                "login failed",
                login_failure_fields(&email, "invalid_credentials", None),
            );
            let mut errs = FieldErrors::new();
            errs.insert("email", "Email atau password salah.");
            return Err(UseCaseError::Validation(errs));
        };

        let mut intended = None;
        if let Some(old_id) = input.old_session_id.as_deref().filter(|s| !s.is_empty()) {
            intended = self
                .sessions
                .take_intended(log, old_id)
                .await
                .ok()
                .flatten();
            let _ = self.sessions.delete(log, old_id).await;
        }

        let session = match self
            .sessions
            .create_for_user(log, user.id, input.remember)
            .await
        {
            Ok(session) => session,
            Err(err) => {
                let mut f = db_error_fields(&err);
                f.insert("event_action".into(), json!("auth.login"));
                f.insert("event_outcome".into(), json!("failure"));
                f.insert("user_id".into(), json!(user.id));
                logger.error("failed to create login session", f);
                return Err(UseCaseError::Repository(err));
            }
        };

        logger.info(
            "login succeeded",
            fields([
                ("event_action", json!("auth.login")),
                ("event_outcome", json!("success")),
                ("user_id", json!(user.id)),
                ("user_role", json!(user.role)),
                ("email", json!(user.email)),
                ("remember", json!(input.remember)),
            ]),
        );

        Ok(LoginResult {
            session,
            user,
            intended_url: intended,
            remember: input.remember,
        })
    }

    /// Menghapus sesi pengguna yang sedang login.
    pub async fn logout(
        &self,
        log: &Logger,
        session_id: &str,
        user: Option<&User>,
    ) -> Result<(), UseCaseError> {
        let logger = self.logger(log);
        if let Err(err) = self.sessions.delete(log, session_id).await {
            let mut f = db_error_fields(&err);
            f.insert("event_action".into(), json!("auth.logout"));
            f.insert("event_outcome".into(), json!("failure"));
            logger.error("failed to delete session on logout", f);
            return Err(UseCaseError::Repository(err));
        }

        let mut f = fields([
            ("event_action", json!("auth.logout")),
            ("event_outcome", json!("success")),
        ]);
        if let Some(user) = user {
            f.insert("user_id".into(), json!(user.id));
            f.insert("user_role".into(), json!(user.role));
        }
        logger.info("logout succeeded", f);
        Ok(())
    }
}

fn login_failure_fields(email: &str, reason: &str, errs: Option<&FieldErrors>) -> Fields {
    let mut f = fields([
        ("event_action", json!("auth.login")),
        ("event_outcome", json!("failure")),
        ("reason", json!(reason)),
    ]);
    if !email.is_empty() {
        f.insert("email".into(), json!(email));
    }
    if let Some(errs) = errs.filter(|e| !e.is_empty()) {
        f.insert("invalid_fields".into(), json!(errs.keys()));
    }
    f
}
