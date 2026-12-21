use std::sync::Arc;

use axum::Extension;
use axum::extract::{Form, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde::Deserialize;
use serde_json::json;

use super::AppState;
use super::context::{RequestInfo, SessionContext};
use super::middleware::{require_login, verify_csrf};
use super::response;
use super::view::{base_context, set};
use crate::domain::errors::{FieldErrors, UseCaseError};
use crate::infrastructure::logging::RequestContext;
use crate::usecase::auth::LoginInput;

const LOGIN_TITLE: &str = "Masuk — Katalog Peralatan Kantor";

#[derive(Debug, Default, Deserialize)]
pub struct LoginForm {
    #[serde(default)]
    pub _token: String,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub remember: Option<String>,
}

fn logged_in(sess: &Option<SessionContext>) -> bool {
    sess.as_ref().and_then(|ctx| ctx.user.as_ref()).is_some()
}

pub async fn login_form(
    State(state): State<AppState>,
    Extension(rc): Extension<RequestContext>,
    Extension(sess): Extension<Option<SessionContext>>,
) -> Response {
    if logged_in(&sess) {
        return response::redirect("/equipment");
    }
    let ctx = base_context(&state, &rc, &sess, LOGIN_TITLE).await;
    response::render_page(&state, &rc.logger, StatusCode::OK, "login.html", ctx)
}

async fn render_login_error(
    state: &AppState,
    rc: &RequestContext,
    sess: &Option<SessionContext>,
    email: &str,
    errors: &FieldErrors,
) -> Response {
    let mut ctx = base_context(state, rc, sess, LOGIN_TITLE).await;
    set(&mut ctx, "old_email", json!(email));
    set(&mut ctx, "errors", json!(errors.0));
    response::render_page(
        state,
        &rc.logger,
        StatusCode::UNPROCESSABLE_ENTITY,
        "login.html",
        ctx,
    )
}

pub async fn login_submit(
    State(state): State<AppState>,
    Extension(rc): Extension<RequestContext>,
    Extension(info): Extension<Arc<RequestInfo>>,
    Extension(sess): Extension<Option<SessionContext>>,
    headers: HeaderMap,
    Form(form): Form<LoginForm>,
) -> Response {
    if logged_in(&sess) {
        return response::redirect("/equipment");
    }
    if !verify_csrf(&rc, &info, &sess, &form._token, &headers) {
        return response::csrf_failed();
    }

    let email = form.email.as_deref().unwrap_or("").trim().to_string();
    let remember = form
        .remember
        .as_deref()
        .map(|v| !v.is_empty())
        .unwrap_or(false);
    let input = LoginInput {
        email: email.clone(),
        password: form.password.clone().unwrap_or_default(),
        remember,
        old_session_id: sess.as_ref().map(|ctx| ctx.session.id.clone()),
    };

    match state.auth.login(&rc.logger, input).await {
        Ok(result) => {
            let mut resp = response::redirect(safe_intended(result.intended_url.as_deref()));
            let max_age = if result.remember {
                Some(state.sessions.remember_max_age())
            } else {
                None
            };
            response::append_set_cookie(
                &mut resp,
                &response::cookie_header(&state.cfg.cookie_name, &result.session.id, max_age),
            );
            resp
        }
        Err(UseCaseError::Validation(errs)) => {
            render_login_error(&state, &rc, &sess, &email, &errs).await
        }
        Err(_) => response::server_error(),
    }
}

fn safe_intended(intended: Option<&str>) -> &str {
    match intended {
        Some(url) if url.starts_with('/') && !url.starts_with("//") => url,
        _ => "/equipment",
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct LogoutForm {
    #[serde(default)]
    pub _token: String,
}

pub async fn logout(
    State(state): State<AppState>,
    Extension(rc): Extension<RequestContext>,
    Extension(info): Extension<Arc<RequestInfo>>,
    Extension(sess): Extension<Option<SessionContext>>,
    headers: HeaderMap,
    Form(form): Form<LogoutForm>,
) -> Response {
    let sctx = match require_login(&state, &rc, &sess, None).await {
        Ok(ctx) => ctx,
        Err(resp) => return resp,
    };
    if !verify_csrf(&rc, &info, &sess, &form._token, &headers) {
        return response::csrf_failed();
    }
    let _ = state
        .auth
        .logout(&rc.logger, &sctx.session.id, sctx.user.as_ref())
        .await;
    let mut resp = response::redirect("/login");
    response::append_set_cookie(&mut resp, &response::clear_cookie(&state.cfg.cookie_name));
    resp
}
