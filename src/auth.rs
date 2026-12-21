use axum::http::header::{self, HeaderValue, LOCATION, SET_COOKIE};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use chrono::{Duration, Utc};
use uuid::Uuid;

use crate::config::Config;
use crate::models::{Session, User};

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

/// Token acak 64 karakter heksadesimal untuk id sesi dan token CSRF.
pub fn new_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

pub fn hash_password(password: &str, cost: u32) -> Result<String, bcrypt::BcryptError> {
    bcrypt::hash(password, cost)
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    bcrypt::verify(password, hash).unwrap_or(false)
}

pub fn expiry_string(cfg: &Config, remember: bool) -> String {
    let secs = if remember {
        cfg.remember_lifetime_secs
    } else {
        cfg.session_lifetime_secs
    };
    (Utc::now() + Duration::seconds(secs))
        .format("%Y-%m-%d %H:%M:%S")
        .to_string()
}

pub fn initial(name: &str) -> String {
    name.trim()
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect::<String>())
        .unwrap_or_else(|| "?".to_string())
}

pub fn cookie_header(name: &str, value: &str, max_age: Option<i64>) -> String {
    match max_age {
        Some(secs) => format!("{name}={value}; Path=/; Max-Age={secs}; HttpOnly; SameSite=Lax"),
        None => format!("{name}={value}; Path=/; HttpOnly; SameSite=Lax"),
    }
}

pub fn clear_cookie(name: &str) -> String {
    format!("{name}=; Path=/; Max-Age=0; HttpOnly; SameSite=Lax")
}

pub fn append_set_cookie(resp: &mut Response, cookie: &str) {
    if let Ok(value) = HeaderValue::from_str(cookie) {
        resp.headers_mut().append(SET_COOKIE, value);
    }
}

/// Membaca nilai cookie tertentu dari header Cookie request.
pub fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in raw.split(';') {
        let part = part.trim();
        if let Some((key, value)) = part.split_once('=') {
            if key.trim() == name {
                return Some(value.trim().to_string());
            }
        }
    }
    None
}

/// Token CSRF diambil dari field form `_token` atau header `X-CSRF-TOKEN`.
pub fn csrf_ok(ctx: &SessionContext, form_token: &str, headers: &HeaderMap) -> bool {
    let token = if !form_token.is_empty() {
        form_token
    } else {
        headers
            .get("x-csrf-token")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
    };
    !token.is_empty() && token == ctx.session.csrf_token
}

pub fn html_response(status: StatusCode, html: String) -> Response {
    (
        status,
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        html,
    )
        .into_response()
}

pub fn redirect(location: &str) -> Response {
    (StatusCode::FOUND, [(LOCATION, location.to_string())]).into_response()
}

pub fn forbidden() -> Response {
    (
        StatusCode::FORBIDDEN,
        "403 Forbidden — Anda tidak memiliki akses untuk aksi ini.",
    )
        .into_response()
}

pub fn csrf_failed() -> Response {
    (
        StatusCode::from_u16(419).unwrap_or(StatusCode::FORBIDDEN),
        "419 Page Expired — CSRF token tidak cocok.",
    )
        .into_response()
}

pub fn not_found() -> Response {
    (StatusCode::NOT_FOUND, "404 Not Found").into_response()
}

pub fn server_error() -> Response {
    (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error").into_response()
}
