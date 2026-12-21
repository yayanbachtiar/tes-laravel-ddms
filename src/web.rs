use std::collections::HashMap;

use axum::Extension;
use axum::extract::{Form, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::AppState;
use crate::auth::{
    SessionContext, append_set_cookie, clear_cookie, cookie_header, csrf_failed, csrf_ok,
    expiry_string, forbidden, html_response, initial, new_token, not_found, redirect, server_error,
    verify_password,
};
use crate::models::{Equipment, Session};
use crate::templates;
use crate::validate::{EquipmentForm, FormValues, is_valid_email, validate_equipment};

fn set(ctx: &mut Value, key: &str, value: Value) {
    if let Some(obj) = ctx.as_object_mut() {
        obj.insert(key.to_string(), value);
    }
}

fn render_page(state: &AppState, status: StatusCode, template: &str, ctx: Value) -> Response {
    match templates::render(&state.env, template, ctx) {
        Ok(html) => html_response(status, html),
        Err(err) => {
            eprintln!("render {template} gagal: {err}");
            server_error()
        }
    }
}

fn logged_in(sess: &Option<SessionContext>) -> Option<&SessionContext> {
    sess.as_ref().filter(|ctx| ctx.user.is_some())
}

/// Memastikan pengguna sudah login. Bila belum, menyimpan URL yang dituju
/// lalu mengembalikan response redirect ke /login.
async fn require_login(
    state: &AppState,
    sess: &Option<SessionContext>,
    intended: Option<&str>,
) -> Result<SessionContext, Response> {
    if let Some(ctx) = logged_in(sess) {
        return Ok(ctx.clone());
    }
    if let (Some(ctx), Some(url)) = (sess.as_ref(), intended) {
        let _ = state.db.set_intended(&ctx.session.id, url).await;
    }
    Err(redirect("/login"))
}

/// Konteks dasar template: data pengguna, token CSRF, dan pesan flash.
async fn base_context(state: &AppState, sess: &Option<SessionContext>, title: &str) -> Value {
    let user = sess.as_ref().and_then(|ctx| ctx.user.as_ref());
    let is_admin = user.map(|u| u.is_admin()).unwrap_or(false);

    let (csrf, flash_success) = match sess.as_ref() {
        Some(ctx) => {
            let flash = state.db.take_flash(&ctx.session.id).await.unwrap_or(None);
            (ctx.session.csrf_token.clone(), flash)
        }
        None => (String::new(), None),
    };

    let user_value: Option<Value> = user.map(|u| {
        json!({
            "id": u.id,
            "name": u.name,
            "email": u.email,
            "role": u.role,
            "initial": initial(&u.name),
            "role_label": if u.is_admin() { "Admin" } else { "Viewer" },
        })
    });

    json!({
        "title": title,
        "user": user_value,
        "is_admin": is_admin,
        "nav_equipment": false,
        "csrf": csrf,
        "flash_success": flash_success,
        "old_email": "",
        "errors": {},
    })
}

// ---- Autentikasi ----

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

pub async fn login_form(
    State(state): State<AppState>,
    Extension(sess): Extension<Option<SessionContext>>,
) -> Response {
    if logged_in(&sess).is_some() {
        return redirect("/equipment");
    }
    let ctx = base_context(&state, &sess, "Masuk — Katalog Peralatan Kantor").await;
    render_page(&state, StatusCode::OK, "login.html", ctx)
}

async fn render_login_error(
    state: &AppState,
    sess: &Option<SessionContext>,
    email: &str,
    errors: HashMap<&'static str, &'static str>,
) -> Response {
    let mut ctx = base_context(state, sess, "Masuk — Katalog Peralatan Kantor").await;
    set(&mut ctx, "old_email", json!(email));
    set(&mut ctx, "errors", json!(errors));
    render_page(state, StatusCode::UNPROCESSABLE_ENTITY, "login.html", ctx)
}

pub async fn login_submit(
    State(state): State<AppState>,
    Extension(sess): Extension<Option<SessionContext>>,
    headers: HeaderMap,
    Form(form): Form<LoginForm>,
) -> Response {
    if logged_in(&sess).is_some() {
        return redirect("/equipment");
    }
    let Some(sctx) = sess.as_ref() else {
        return csrf_failed();
    };
    if !csrf_ok(sctx, &form._token, &headers) {
        return csrf_failed();
    }

    let email = form.email.as_deref().unwrap_or("").trim().to_string();
    let password = form.password.clone().unwrap_or_default();

    let mut errors: HashMap<&'static str, &'static str> = HashMap::new();
    if email.is_empty() {
        errors.insert("email", "Email wajib diisi.");
    } else if !is_valid_email(&email) {
        errors.insert("email", "Format email tidak valid.");
    }
    if password.is_empty() {
        errors.insert("password", "Password wajib diisi.");
    }
    if !errors.is_empty() {
        return render_login_error(&state, &sess, &email, errors).await;
    }

    let user = match state.db.user_by_email(&email).await {
        Ok(user) => user,
        Err(err) => {
            eprintln!("db: {err}");
            return server_error();
        }
    };

    let Some(user) = user.filter(|u| verify_password(&password, &u.password)) else {
        let mut errors: HashMap<&'static str, &'static str> = HashMap::new();
        errors.insert("email", "Email atau password salah.");
        return render_login_error(&state, &sess, &email, errors).await;
    };

    let remember = form
        .remember
        .as_deref()
        .map(|v| !v.is_empty())
        .unwrap_or(false);

    let intended = state
        .db
        .take_intended(&sctx.session.id)
        .await
        .ok()
        .flatten();
    let _ = state.db.delete_session(&sctx.session.id).await;

    let new_session = Session {
        id: new_token(),
        user_id: Some(user.id),
        csrf_token: new_token(),
        flash_success: None,
        intended_url: None,
        expires_at: expiry_string(&state.cfg, remember),
    };
    if let Err(err) = state.db.create_session(&new_session).await {
        eprintln!("db: {err}");
        return server_error();
    }

    let mut resp = redirect(safe_intended(intended.as_deref()));
    let max_age = if remember {
        Some(state.cfg.remember_lifetime_secs)
    } else {
        None
    };
    append_set_cookie(
        &mut resp,
        &cookie_header(&state.cfg.cookie_name, &new_session.id, max_age),
    );
    resp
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
    Extension(sess): Extension<Option<SessionContext>>,
    headers: HeaderMap,
    Form(form): Form<LogoutForm>,
) -> Response {
    let ctx = match require_login(&state, &sess, None).await {
        Ok(ctx) => ctx,
        Err(resp) => return resp,
    };
    if !csrf_ok(&ctx, &form._token, &headers) {
        return csrf_failed();
    }
    let _ = state.db.delete_session(&ctx.session.id).await;
    let mut resp = redirect("/login");
    append_set_cookie(&mut resp, &clear_cookie(&state.cfg.cookie_name));
    resp
}

// ---- Daftar peralatan ----

pub async fn equipment_index(
    State(state): State<AppState>,
    Extension(sess): Extension<Option<SessionContext>>,
) -> Response {
    let sctx = match require_login(&state, &sess, Some("/equipment")).await {
        Ok(ctx) => ctx,
        Err(resp) => return resp,
    };

    let categories = match state.db.categories().await {
        Ok(categories) => categories,
        Err(err) => {
            eprintln!("db: {err}");
            return server_error();
        }
    };

    let mut ctx = base_context(&state, &sess, "Daftar Peralatan — Katalog Peralatan Kantor").await;
    let config = json!({
        "apiUrl": "/api/equipment",
        "isAdmin": sctx.is_admin(),
        "editUrlTemplate": "/equipment/__ID__/edit",
        "deleteUrlTemplate": "/equipment/__ID__",
    });
    set(&mut ctx, "nav_equipment", json!(true));
    set(&mut ctx, "categories", json!(categories));
    set(
        &mut ctx,
        "config_json",
        json!(serde_json::to_string(&config).unwrap_or_else(|_| "{}".into())),
    );
    render_page(&state, StatusCode::OK, "equipment_index.html", ctx)
}

// ---- Form tambah / ubah ----

#[derive(Clone, Copy, PartialEq, Eq)]
enum FormMode {
    Create,
    Edit,
}

#[allow(clippy::too_many_arguments)]
async fn render_form(
    state: &AppState,
    sess: &Option<SessionContext>,
    status: StatusCode,
    mode: FormMode,
    equipment: Option<&Equipment>,
    values: &FormValues,
    errors: &HashMap<String, String>,
) -> Response {
    let categories = match state.db.categories().await {
        Ok(categories) => categories,
        Err(err) => {
            eprintln!("db: {err}");
            return server_error();
        }
    };

    let (title, template, form_action, submit_label) = match mode {
        FormMode::Create => (
            "Tambah Peralatan — Katalog Peralatan Kantor",
            "equipment_create.html",
            "/equipment".to_string(),
            "Simpan Peralatan",
        ),
        FormMode::Edit => (
            "Ubah Peralatan — Katalog Peralatan Kantor",
            "equipment_edit.html",
            format!("/equipment/{}", equipment.map(|e| e.id).unwrap_or(0)),
            "Simpan Perubahan",
        ),
    };

    let mut ctx = base_context(state, sess, title).await;
    set(&mut ctx, "nav_equipment", json!(true));
    set(&mut ctx, "categories", json!(categories));
    set(&mut ctx, "errors", json!(errors));
    set(&mut ctx, "code_value", json!(values.code));
    set(&mut ctx, "name_value", json!(values.name));
    set(&mut ctx, "category_value", json!(values.category_id));
    set(&mut ctx, "status_value", json!(values.status));
    set(&mut ctx, "form_action", json!(form_action));
    set(&mut ctx, "submit_label", json!(submit_label));
    set(
        &mut ctx,
        "equipment_code",
        json!(equipment.map(|e| e.code.clone()).unwrap_or_default()),
    );
    render_page(state, status, template, ctx)
}

async fn find_equipment(state: &AppState, id_str: &str) -> Result<Equipment, Response> {
    let id: i64 = match id_str.parse() {
        Ok(id) if id > 0 => id,
        _ => return Err(not_found()),
    };
    match state.db.equipment_by_id(id).await {
        Ok(Some(equipment)) => Ok(equipment),
        Ok(None) => Err(not_found()),
        Err(err) => {
            eprintln!("db: {err}");
            Err(server_error())
        }
    }
}

pub async fn equipment_create(
    State(state): State<AppState>,
    Extension(sess): Extension<Option<SessionContext>>,
) -> Response {
    let sctx = match require_login(&state, &sess, Some("/equipment/create")).await {
        Ok(ctx) => ctx,
        Err(resp) => return resp,
    };
    if !sctx.is_admin() {
        return forbidden();
    }
    render_form(
        &state,
        &sess,
        StatusCode::OK,
        FormMode::Create,
        None,
        &FormValues::for_create(),
        &HashMap::new(),
    )
    .await
}

pub async fn equipment_store(
    State(state): State<AppState>,
    Extension(sess): Extension<Option<SessionContext>>,
    headers: HeaderMap,
    Form(form): Form<EquipmentForm>,
) -> Response {
    let sctx = match require_login(&state, &sess, Some("/equipment")).await {
        Ok(ctx) => ctx,
        Err(resp) => return resp,
    };
    // Otorisasi ditegakkan sebelum CSRF dan validasi: viewer selalu 403.
    if !sctx.is_admin() {
        return forbidden();
    }
    if !csrf_ok(&sctx, form.token(), &headers) {
        return csrf_failed();
    }

    let values = FormValues::from_form(&form);
    let (input, errors) = validate_equipment(&state.db, &form, None).await;
    if !errors.is_empty() {
        return render_form(
            &state,
            &sess,
            StatusCode::UNPROCESSABLE_ENTITY,
            FormMode::Create,
            None,
            &values,
            &errors,
        )
        .await;
    }

    if let Err(err) = state.db.create_equipment(&input).await {
        eprintln!("db: {err}");
        return server_error();
    }
    if let Some(ctx) = sess.as_ref() {
        let _ = state
            .db
            .set_flash(&ctx.session.id, "Peralatan berhasil ditambahkan.")
            .await;
    }
    redirect("/equipment")
}

pub async fn equipment_edit(
    State(state): State<AppState>,
    Extension(sess): Extension<Option<SessionContext>>,
    Path(id): Path<String>,
) -> Response {
    let intended = format!("/equipment/{id}/edit");
    let sctx = match require_login(&state, &sess, Some(&intended)).await {
        Ok(ctx) => ctx,
        Err(resp) => return resp,
    };
    if !sctx.is_admin() {
        return forbidden();
    }
    let equipment = match find_equipment(&state, &id).await {
        Ok(equipment) => equipment,
        Err(resp) => return resp,
    };
    let values = FormValues {
        code: equipment.code.clone(),
        name: equipment.name.clone(),
        category_id: equipment.category_id.to_string(),
        status: equipment.status.clone(),
    };
    render_form(
        &state,
        &sess,
        StatusCode::OK,
        FormMode::Edit,
        Some(&equipment),
        &values,
        &HashMap::new(),
    )
    .await
}

async fn update_equipment_inner(
    state: &AppState,
    sess: &Option<SessionContext>,
    headers: &HeaderMap,
    id_str: &str,
    form: &EquipmentForm,
) -> Response {
    let sctx = match require_login(state, sess, None).await {
        Ok(ctx) => ctx,
        Err(resp) => return resp,
    };
    if !sctx.is_admin() {
        return forbidden();
    }
    if !csrf_ok(&sctx, form.token(), headers) {
        return csrf_failed();
    }
    let equipment = match find_equipment(state, id_str).await {
        Ok(equipment) => equipment,
        Err(resp) => return resp,
    };

    let values = FormValues::from_form(form);
    let (input, errors) = validate_equipment(&state.db, form, Some(equipment.id)).await;
    if !errors.is_empty() {
        return render_form(
            state,
            sess,
            StatusCode::UNPROCESSABLE_ENTITY,
            FormMode::Edit,
            Some(&equipment),
            &values,
            &errors,
        )
        .await;
    }

    if let Err(err) = state.db.update_equipment(equipment.id, &input).await {
        eprintln!("db: {err}");
        return server_error();
    }
    if let Some(ctx) = sess.as_ref() {
        let _ = state
            .db
            .set_flash(&ctx.session.id, "Peralatan berhasil diperbarui.")
            .await;
    }
    redirect("/equipment")
}

async fn destroy_equipment_inner(
    state: &AppState,
    sess: &Option<SessionContext>,
    headers: &HeaderMap,
    id_str: &str,
    token: &str,
) -> Response {
    let sctx = match require_login(state, sess, None).await {
        Ok(ctx) => ctx,
        Err(resp) => return resp,
    };
    if !sctx.is_admin() {
        return forbidden();
    }
    if !csrf_ok(&sctx, token, headers) {
        return csrf_failed();
    }
    let equipment = match find_equipment(state, id_str).await {
        Ok(equipment) => equipment,
        Err(resp) => return resp,
    };

    if let Err(err) = state.db.delete_equipment(equipment.id).await {
        eprintln!("db: {err}");
        return server_error();
    }
    if let Some(ctx) = sess.as_ref() {
        let _ = state
            .db
            .set_flash(&ctx.session.id, "Peralatan berhasil dihapus.")
            .await;
    }
    redirect("/equipment")
}

/// Menangani POST /equipment/{id}: form HTML mengirim `_method=PUT` untuk
/// mengubah data atau `_method=DELETE` untuk menghapus.
pub async fn equipment_update_or_delete(
    State(state): State<AppState>,
    Extension(sess): Extension<Option<SessionContext>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Form(form): Form<EquipmentForm>,
) -> Response {
    let is_delete = form
        .method_override()
        .map(|m| m.eq_ignore_ascii_case("DELETE"))
        .unwrap_or(false);
    if is_delete {
        let token = form.token().to_string();
        destroy_equipment_inner(&state, &sess, &headers, &id, &token).await
    } else {
        update_equipment_inner(&state, &sess, &headers, &id, &form).await
    }
}

/// PUT /equipment/{id} langsung (tanpa `_method`).
pub async fn equipment_update_direct(
    State(state): State<AppState>,
    Extension(sess): Extension<Option<SessionContext>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Form(form): Form<EquipmentForm>,
) -> Response {
    update_equipment_inner(&state, &sess, &headers, &id, &form).await
}

#[derive(Debug, Default, Deserialize)]
pub struct TokenQuery {
    #[serde(default)]
    pub _token: Option<String>,
}

/// DELETE /equipment/{id} langsung; token CSRF lewat query `_token` atau
/// header `X-CSRF-TOKEN`.
pub async fn equipment_destroy_direct(
    State(state): State<AppState>,
    Extension(sess): Extension<Option<SessionContext>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(query): Query<TokenQuery>,
) -> Response {
    let token = query._token.unwrap_or_default();
    destroy_equipment_inner(&state, &sess, &headers, &id, &token).await
}
