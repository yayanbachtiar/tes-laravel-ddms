use axum::Json;
use axum::http::header::{self, HeaderValue, LOCATION, SET_COOKIE};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::Value;

use super::AppState;
use super::templates;
use crate::infrastructure::logging::{Logger, fields};

/// Merender template menjadi respons HTML. Kesalahan render dicatat sebagai
/// log error dan tidak menghasilkan halaman setengah jadi.
pub fn render_page(
    state: &AppState,
    log: &Logger,
    status: StatusCode,
    template: &str,
    ctx: Value,
) -> Response {
    match templates::render(&state.templates, template, ctx) {
        Ok(html) => html_response(status, html),
        Err(err) => {
            log.named("http").error(
                "template render failed",
                fields([
                    ("event_action", serde_json::json!("template.render_failed")),
                    ("event_outcome", serde_json::json!("failure")),
                    ("error_type", serde_json::json!("template_error")),
                    ("error_message", serde_json::json!(err.to_string())),
                    ("template", serde_json::json!(template)),
                ]),
            );
            server_error()
        }
    }
}

pub fn html_response(status: StatusCode, html: String) -> Response {
    (
        status,
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        html,
    )
        .into_response()
}

pub fn json_response(status: StatusCode, payload: Value) -> Response {
    (status, Json(payload)).into_response()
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
