use std::net::SocketAddr;
use std::panic::AssertUnwindSafe;
use std::sync::Arc;
use std::time::Instant;

use axum::body::Body;
use axum::extract::{ConnectInfo, Request, State};
use axum::http::header::{self, HeaderName, HeaderValue};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use futures_util::FutureExt;
use serde_json::json;

use super::AppState;
use super::context::{RequestInfo, SessionContext, SharedRequestInfo};
use super::response;
use crate::infrastructure::logging::{RequestContext, fields};

/// Middleware terluar: memberi trace_id/span_id (dari header traceparent,
/// X-Cloud-Trace-Context, atau X-Request-ID bila ada; selain itu dibuat
/// acak), menaruh konteks request ke extensions, menangkap panic, lalu
/// menulis satu baris log akses setelah request selesai.
pub async fn request_logging_middleware(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Response {
    let (trace_id, span_id) = trace_from_request(req.headers());
    let method = req.method().as_str().to_string();
    let path = req.uri().path().to_string();
    let peer = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|info| info.0);
    let client_ip = client_ip(req.headers(), peer);
    let user_agent = truncate(
        req.headers()
            .get(header::USER_AGENT)
            .and_then(|v| v.to_str().ok())
            .unwrap_or(""),
        512,
    );

    let req_log = state.log.with_request(&trace_id, &span_id).named("http");
    let info = Arc::new(RequestInfo::new(
        method.clone(),
        path.clone(),
        client_ip.clone(),
        user_agent.clone(),
    ));

    req.extensions_mut().insert(RequestContext {
        trace_id: trace_id.clone(),
        span_id,
        logger: req_log.clone(),
    });
    req.extensions_mut().insert(info.clone());

    let start = Instant::now();
    let outcome = AssertUnwindSafe(next.run(req)).catch_unwind().await;
    let elapsed = start.elapsed();

    let (mut response, status, bytes) = match outcome {
        Ok(response) => {
            let status = response.status();
            let (response, bytes) = buffer_response(response).await;
            (response, status, bytes)
        }
        Err(payload) => {
            let message = panic_message(&payload);
            req_log.error(
                "panic recovered",
                fields([
                    ("event_action", json!("http.panic")),
                    ("event_outcome", json!("failure")),
                    ("error_type", json!("panic")),
                    ("error_message", json!(message)),
                    ("http_request_method", json!(method)),
                    ("http_request_path", json!(path)),
                ]),
            );
            let panic_response = if path.starts_with("/api/") {
                response::json_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    json!({ "message": "Terjadi kesalahan pada server." }),
                )
            } else {
                (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error").into_response()
            };
            let status = panic_response.status();
            let (panic_response, bytes) = buffer_response(panic_response).await;
            (panic_response, status, bytes)
        }
    };

    if let Ok(value) = HeaderValue::from_str(&trace_id) {
        response
            .headers_mut()
            .insert(HeaderName::from_static("x-request-id"), value);
    }

    let status_code = status.as_u16();
    let outcome_label = if status_code >= 400 {
        "failure"
    } else {
        "success"
    };
    let mut f = fields([
        ("event_action", json!("http.request")),
        ("event_outcome", json!(outcome_label)),
        ("http_request_method", json!(method)),
        ("http_request_path", json!(path)),
        ("http_response_status", json!(status_code)),
        (
            "http_response_latency_ms",
            json!(round2(elapsed.as_secs_f64() * 1000.0)),
        ),
        ("http_response_bytes", json!(bytes)),
        ("client_ip", json!(client_ip)),
        ("user_agent", json!(user_agent)),
    ]);
    if let Some((user_id, role)) = info.actor() {
        f.insert("user_id".into(), json!(user_id));
        f.insert("user_role".into(), json!(role));
    }

    const MESSAGE: &str = "http request completed";
    if status_code >= 500 {
        req_log.error(MESSAGE, f);
    } else if status_code >= 400 {
        req_log.warn(MESSAGE, f);
    } else {
        req_log.info(MESSAGE, f);
    }

    response
}

/// Mengumpulkan body respons lebih dulu agar jumlah byte dapat dicatat dan
/// log akses benar-benar ditulis setelah handler selesai.
async fn buffer_response(resp: Response) -> (Response, usize) {
    let (parts, body) = resp.into_parts();
    match axum::body::to_bytes(body, usize::MAX).await {
        Ok(bytes) => {
            let len = bytes.len();
            (Response::from_parts(parts, Body::from(bytes)), len)
        }
        Err(_) => (Response::from_parts(parts, Body::empty()), 0),
    }
}

/// Middleware sesi: memuat sesi dari cookie (atau membuat sesi tamu untuk
/// halaman web), menaruh sesi dan pengguna ke extensions, serta memperkaya
/// logger request dengan identitas pengguna.
pub async fn session_middleware(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Response {
    let is_api = req.uri().path().starts_with("/api/");
    let base_logger = req
        .extensions()
        .get::<RequestContext>()
        .map(|rc| rc.logger.clone())
        .unwrap_or_else(|| state.log.clone());

    let mut ctx: Option<SessionContext> = None;
    if let Some(id) = response::cookie_value(req.headers(), &state.cfg.cookie_name) {
        if let Ok(Some((session, user))) = state.sessions.resolve(&base_logger, &id).await {
            ctx = Some(SessionContext { session, user });
        }
    }

    let mut new_cookie: Option<String> = None;
    if ctx.is_none() && !is_api {
        match state.sessions.create_guest(&base_logger).await {
            Ok(session) => {
                new_cookie = Some(session.id.clone());
                ctx = Some(SessionContext {
                    session,
                    user: None,
                });
            }
            Err(_) => return response::server_error(),
        }
    }

    if let Some(user) = ctx.as_ref().and_then(|c| c.user.as_ref()) {
        if let Some(info) = req.extensions().get::<SharedRequestInfo>() {
            info.set_user(Some(user));
        }
        if let Some(rc) = req.extensions().get::<RequestContext>().cloned() {
            let enriched = rc.logger.with_fields(fields([
                ("user_id", json!(user.id)),
                ("user_role", json!(user.role)),
            ]));
            req.extensions_mut().insert(RequestContext {
                trace_id: rc.trace_id,
                span_id: rc.span_id,
                logger: enriched,
            });
        }
    }

    req.extensions_mut().insert(ctx);

    let mut res = next.run(req).await;
    if let Some(id) = new_cookie {
        let cookie = response::cookie_header(&state.cfg.cookie_name, &id, None);
        response::append_set_cookie(&mut res, &cookie);
    }
    res
}

/// Memastikan pengguna sudah login. Bila belum, menyimpan URL yang dituju
/// (untuk request GET) lalu mengembalikan redirect ke /login.
pub async fn require_login(
    state: &AppState,
    rc: &RequestContext,
    sess: &Option<SessionContext>,
    intended: Option<&str>,
) -> Result<SessionContext, Response> {
    if let Some(sctx) = sess.as_ref().filter(|s| s.user.is_some()) {
        return Ok(sctx.clone());
    }
    if let (Some(sctx), Some(url)) = (sess.as_ref(), intended) {
        let _ = state
            .sessions
            .set_intended(&rc.logger, &sctx.session.id, url)
            .await;
    }
    Err(response::redirect("/login"))
}

/// Menolak pengguna non-admin dengan HTTP 403 dan mencatat log keamanan.
/// Pemeriksaan ini dilakukan di backend sebelum CSRF dan validasi apa pun.
pub async fn require_admin(
    state: &AppState,
    rc: &RequestContext,
    info: &RequestInfo,
    sess: &Option<SessionContext>,
    intended: Option<&str>,
) -> Result<SessionContext, Response> {
    let sctx = require_login(state, rc, sess, intended).await?;
    if !sctx.is_admin() {
        rc.logger.named("security").warn(
            "access denied",
            fields([
                ("event_action", json!("security.access_denied")),
                ("event_outcome", json!("denied")),
                ("reason", json!("admin_role_required")),
                ("http_request_method", json!(info.method)),
                ("http_request_path", json!(info.path)),
            ]),
        );
        return Err(response::forbidden());
    }
    Ok(sctx)
}

/// Membandingkan token _token pada form (atau header X-CSRF-TOKEN) dengan
/// token milik sesi. Kegagalan dicatat sebagai log keamanan.
pub fn verify_csrf(
    rc: &RequestContext,
    info: &RequestInfo,
    sess: &Option<SessionContext>,
    form_token: &str,
    headers: &HeaderMap,
) -> bool {
    let header_token = headers
        .get("x-csrf-token")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let token = if !form_token.is_empty() {
        form_token
    } else {
        header_token
    };
    let ok = match sess.as_ref() {
        Some(sctx) => !token.is_empty() && token == sctx.session.csrf_token,
        None => false,
    };
    if !ok {
        rc.logger.named("security").warn(
            "csrf verification failed",
            fields([
                ("event_action", json!("security.csrf_failed")),
                ("event_outcome", json!("denied")),
                ("reason", json!("csrf_token_mismatch")),
                ("http_request_method", json!(info.method)),
                ("http_request_path", json!(info.path)),
            ]),
        );
    }
    ok
}

/// Menentukan trace_id dan span_id request. Sumber yang dikenali: header
/// W3C traceparent, X-Cloud-Trace-Context (Google Cloud), atau X-Request-ID
/// 32 karakter hex. Bila tidak ada, dibuat acak.
pub fn trace_from_request(headers: &HeaderMap) -> (String, String) {
    if let Some(tp) = headers.get("traceparent").and_then(|v| v.to_str().ok()) {
        let parts: Vec<&str> = tp.split('-').collect();
        if parts.len() >= 4 && is_hex(parts[1], 32) && is_hex(parts[2], 16) {
            return (parts[1].to_ascii_lowercase(), parts[2].to_ascii_lowercase());
        }
    }
    if let Some(c) = headers
        .get("x-cloud-trace-context")
        .and_then(|v| v.to_str().ok())
    {
        let (trace_part, rest) = c.split_once('/').unwrap_or((c, ""));
        if is_hex_range(trace_part, 16, 32) {
            let span_part = rest.split(';').next().unwrap_or("");
            if let Ok(n) = span_part.parse::<u64>() {
                return (trace_part.to_ascii_lowercase(), format!("{n:016x}"));
            }
            return (trace_part.to_ascii_lowercase(), random_hex(8));
        }
    }
    if let Some(id) = headers.get("x-request-id").and_then(|v| v.to_str().ok()) {
        if is_hex(id, 32) {
            return (id.to_ascii_lowercase(), random_hex(8));
        }
    }
    (random_hex(16), random_hex(8))
}

fn is_hex(s: &str, length: usize) -> bool {
    s.len() == length && is_hex_range(s, length, length)
}

/// Menerima string heksadesimal dengan panjang antara min dan max (inklusif).
/// Dipakai untuk X-Cloud-Trace-Context yang panjang trace id-nya bervariasi.
fn is_hex_range(s: &str, min: usize, max: usize) -> bool {
    if s.len() < min || s.len() > max {
        return false;
    }
    s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn random_hex(n_bytes: usize) -> String {
    let raw = uuid::Uuid::new_v4().simple().to_string();
    raw[..n_bytes * 2].to_string()
}

fn client_ip(headers: &HeaderMap, peer: Option<SocketAddr>) -> String {
    if let Some(xff) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
        if let Some(first) = xff.split(',').next() {
            let ip = first.trim();
            if !ip.is_empty() {
                return ip.to_string();
            }
        }
    }
    match peer {
        Some(addr) => addr.ip().to_string(),
        None => "127.0.0.1".to_string(),
    }
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    s.chars().take(max).collect()
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "unknown panic".to_string()
    }
}
