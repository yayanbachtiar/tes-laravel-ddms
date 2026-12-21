use std::sync::{Arc, Mutex};

use crate::domain::session::Session;
use crate::domain::user::User;

/// Sesi yang sedang aktif pada satu request beserta penggunanya (bila login).
#[derive(Clone)]
pub struct SessionContext {
    pub session: Session,
    pub user: Option<User>,
}

impl SessionContext {
    pub fn is_admin(&self) -> bool {
        self.user.as_ref().map(|u| u.is_admin()).unwrap_or(false)
    }
}

/// Informasi request yang dibagikan middleware ke handler dan log akses.
pub struct RequestInfo {
    pub method: String,
    pub path: String,
    pub client_ip: String,
    pub user_agent: String,
    actor: Mutex<Option<(i64, String)>>,
}

impl RequestInfo {
    pub fn new(method: String, path: String, client_ip: String, user_agent: String) -> Self {
        Self {
            method,
            path,
            client_ip,
            user_agent,
            actor: Mutex::new(None),
        }
    }

    /// Mencatat pengguna yang sedang login agar log akses memuat identitasnya.
    pub fn set_user(&self, user: Option<&User>) {
        if let Ok(mut guard) = self.actor.lock() {
            *guard = user.map(|u| (u.id, u.role.clone()));
        }
    }

    pub fn actor(&self) -> Option<(i64, String)> {
        self.actor.lock().ok().and_then(|guard| guard.clone())
    }
}

/// Alias agar tipe mudah dirujuk dari handler.
pub type SharedRequestInfo = Arc<RequestInfo>;
