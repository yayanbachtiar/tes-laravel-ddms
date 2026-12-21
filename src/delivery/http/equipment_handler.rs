use std::collections::BTreeMap;
use std::sync::Arc;

use axum::Extension;
use axum::extract::{Form, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde::Deserialize;
use serde_json::json;

use super::AppState;
use super::context::{RequestInfo, SessionContext};
use super::middleware::{require_admin, verify_csrf};
use super::response;
use super::view::{base_context, set};
use crate::domain::equipment::{Equipment, STATUS_AKTIF};
use crate::domain::errors::UseCaseError;
use crate::infrastructure::logging::RequestContext;

/// Isian form peralatan. Semua field opsional saat deserialisasi agar
/// pemeriksaan otorisasi dan validasi ditangani aplikasi (bukan framework).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct EquipmentForm {
    #[serde(default)]
    pub _token: String,
    #[serde(default)]
    pub _method: Option<String>,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub category_id: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
}

impl EquipmentForm {
    pub fn token(&self) -> &str {
        &self._token
    }

    pub fn is_delete(&self) -> bool {
        self._method
            .as_deref()
            .map(|m| m.eq_ignore_ascii_case("DELETE"))
            .unwrap_or(false)
    }

    pub fn values(&self) -> FormValues {
        FormValues {
            code: self.code.as_deref().unwrap_or("").trim().to_string(),
            name: self.name.as_deref().unwrap_or("").trim().to_string(),
            category_id: self.category_id.as_deref().unwrap_or("").trim().to_string(),
            status: self.status.as_deref().unwrap_or("").trim().to_string(),
        }
    }

    pub fn to_usecase(&self) -> crate::usecase::equipment::EquipmentForm {
        let v = self.values();
        crate::usecase::equipment::EquipmentForm {
            code: v.code,
            name: v.name,
            category_id: v.category_id,
            status: v.status,
        }
    }
}

/// Nilai form yang ditampilkan kembali di halaman (saat error atau edit).
#[derive(Debug, Clone, Default)]
pub struct FormValues {
    pub code: String,
    pub name: String,
    pub category_id: String,
    pub status: String,
}

impl FormValues {
    pub fn for_create() -> Self {
        FormValues {
            status: STATUS_AKTIF.to_string(),
            ..Default::default()
        }
    }

    pub fn from_equipment(eq: &Equipment) -> Self {
        FormValues {
            code: eq.code.clone(),
            name: eq.name.clone(),
            category_id: eq.category_id.to_string(),
            status: eq.status.clone(),
        }
    }
}

// ---- Daftar peralatan ----

pub async fn equipment_index(
    State(state): State<AppState>,
    Extension(rc): Extension<RequestContext>,
    Extension(sess): Extension<Option<SessionContext>>,
) -> Response {
    let sctx = match super::middleware::require_login(&state, &rc, &sess, Some("/equipment")).await
    {
        Ok(ctx) => ctx,
        Err(resp) => return resp,
    };
    let categories = match state.equipment.list_categories(&rc.logger).await {
        Ok(categories) => categories,
        Err(_) => return response::server_error(),
    };

    let mut ctx = base_context(
        &state,
        &rc,
        &sess,
        "Daftar Peralatan — Katalog Peralatan Kantor",
    )
    .await;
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
    response::render_page(
        &state,
        &rc.logger,
        StatusCode::OK,
        "equipment_index.html",
        ctx,
    )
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
    rc: &RequestContext,
    sess: &Option<SessionContext>,
    status: StatusCode,
    mode: FormMode,
    equipment: Option<&Equipment>,
    values: &FormValues,
    errors: &BTreeMap<String, String>,
) -> Response {
    let categories = match state.equipment.list_categories(&rc.logger).await {
        Ok(categories) => categories,
        Err(_) => return response::server_error(),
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

    let mut ctx = base_context(state, rc, sess, title).await;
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
    response::render_page(state, &rc.logger, status, template, ctx)
}

async fn find_equipment(
    state: &AppState,
    rc: &RequestContext,
    id_str: &str,
) -> Result<Equipment, Response> {
    let id: i64 = match id_str.parse() {
        Ok(id) if id > 0 => id,
        _ => return Err(response::not_found()),
    };
    match state.equipment.get(&rc.logger, id).await {
        Ok(equipment) => Ok(equipment),
        Err(UseCaseError::NotFound) => Err(response::not_found()),
        Err(_) => Err(response::server_error()),
    }
}

pub async fn equipment_create(
    State(state): State<AppState>,
    Extension(rc): Extension<RequestContext>,
    Extension(info): Extension<Arc<RequestInfo>>,
    Extension(sess): Extension<Option<SessionContext>>,
) -> Response {
    if let Err(resp) = require_admin(&state, &rc, &info, &sess, Some("/equipment/create")).await {
        return resp;
    }
    render_form(
        &state,
        &rc,
        &sess,
        StatusCode::OK,
        FormMode::Create,
        None,
        &FormValues::for_create(),
        &BTreeMap::new(),
    )
    .await
}

pub async fn equipment_store(
    State(state): State<AppState>,
    Extension(rc): Extension<RequestContext>,
    Extension(info): Extension<Arc<RequestInfo>>,
    Extension(sess): Extension<Option<SessionContext>>,
    headers: HeaderMap,
    Form(form): Form<EquipmentForm>,
) -> Response {
    if let Err(resp) = require_admin(&state, &rc, &info, &sess, Some("/equipment")).await {
        return resp;
    }
    if !verify_csrf(&rc, &info, &sess, form.token(), &headers) {
        return response::csrf_failed();
    }

    let values = form.values();
    match state.equipment.create(&rc.logger, form.to_usecase()).await {
        Ok(_) => {
            flash(&state, &rc, &sess, "Peralatan berhasil ditambahkan.").await;
            response::redirect("/equipment")
        }
        Err(UseCaseError::Validation(errs)) => {
            render_form(
                &state,
                &rc,
                &sess,
                StatusCode::UNPROCESSABLE_ENTITY,
                FormMode::Create,
                None,
                &values,
                &errs.0,
            )
            .await
        }
        Err(_) => response::server_error(),
    }
}

pub async fn equipment_edit(
    State(state): State<AppState>,
    Extension(rc): Extension<RequestContext>,
    Extension(info): Extension<Arc<RequestInfo>>,
    Extension(sess): Extension<Option<SessionContext>>,
    Path(id): Path<String>,
) -> Response {
    let intended = format!("/equipment/{id}/edit");
    if let Err(resp) = require_admin(&state, &rc, &info, &sess, Some(&intended)).await {
        return resp;
    }
    let equipment = match find_equipment(&state, &rc, &id).await {
        Ok(equipment) => equipment,
        Err(resp) => return resp,
    };
    let values = FormValues::from_equipment(&equipment);
    render_form(
        &state,
        &rc,
        &sess,
        StatusCode::OK,
        FormMode::Edit,
        Some(&equipment),
        &values,
        &BTreeMap::new(),
    )
    .await
}

async fn update_inner(
    state: &AppState,
    rc: &RequestContext,
    info: &RequestInfo,
    sess: &Option<SessionContext>,
    headers: &HeaderMap,
    id_str: &str,
    form: &EquipmentForm,
) -> Response {
    if let Err(resp) = require_admin(state, rc, info, sess, None).await {
        return resp;
    }
    if !verify_csrf(rc, info, sess, form.token(), headers) {
        return response::csrf_failed();
    }
    let equipment = match find_equipment(state, rc, id_str).await {
        Ok(equipment) => equipment,
        Err(resp) => return resp,
    };

    let values = form.values();
    match state
        .equipment
        .update(&rc.logger, equipment.id, form.to_usecase())
        .await
    {
        Ok(_) => {
            flash(state, rc, sess, "Peralatan berhasil diperbarui.").await;
            response::redirect("/equipment")
        }
        Err(UseCaseError::Validation(errs)) => {
            render_form(
                state,
                rc,
                sess,
                StatusCode::UNPROCESSABLE_ENTITY,
                FormMode::Edit,
                Some(&equipment),
                &values,
                &errs.0,
            )
            .await
        }
        Err(UseCaseError::NotFound) => response::not_found(),
        Err(_) => response::server_error(),
    }
}

async fn destroy_inner(
    state: &AppState,
    rc: &RequestContext,
    info: &RequestInfo,
    sess: &Option<SessionContext>,
    headers: &HeaderMap,
    id_str: &str,
    token: &str,
) -> Response {
    if let Err(resp) = require_admin(state, rc, info, sess, None).await {
        return resp;
    }
    if !verify_csrf(rc, info, sess, token, headers) {
        return response::csrf_failed();
    }
    let equipment = match find_equipment(state, rc, id_str).await {
        Ok(equipment) => equipment,
        Err(resp) => return resp,
    };

    match state.equipment.delete(&rc.logger, equipment.id).await {
        Ok(()) => {
            flash(state, rc, sess, "Peralatan berhasil dihapus.").await;
            response::redirect("/equipment")
        }
        Err(UseCaseError::NotFound) => response::not_found(),
        Err(_) => response::server_error(),
    }
}

/// Menangani POST /equipment/{id}: form HTML mengirim `_method=PUT` untuk
/// mengubah data atau `_method=DELETE` untuk menghapus.
pub async fn equipment_update_or_delete(
    State(state): State<AppState>,
    Extension(rc): Extension<RequestContext>,
    Extension(info): Extension<Arc<RequestInfo>>,
    Extension(sess): Extension<Option<SessionContext>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Form(form): Form<EquipmentForm>,
) -> Response {
    if form.is_delete() {
        let token = form.token().to_string();
        destroy_inner(&state, &rc, &info, &sess, &headers, &id, &token).await
    } else {
        update_inner(&state, &rc, &info, &sess, &headers, &id, &form).await
    }
}

/// PUT /equipment/{id} langsung (tanpa `_method`).
pub async fn equipment_update_direct(
    State(state): State<AppState>,
    Extension(rc): Extension<RequestContext>,
    Extension(info): Extension<Arc<RequestInfo>>,
    Extension(sess): Extension<Option<SessionContext>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Form(form): Form<EquipmentForm>,
) -> Response {
    update_inner(&state, &rc, &info, &sess, &headers, &id, &form).await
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
    Extension(rc): Extension<RequestContext>,
    Extension(info): Extension<Arc<RequestInfo>>,
    Extension(sess): Extension<Option<SessionContext>>,
    Path(id): Path<String>,
    Query(query): Query<TokenQuery>,
    headers: HeaderMap,
) -> Response {
    let token = query._token.unwrap_or_default();
    destroy_inner(&state, &rc, &info, &sess, &headers, &id, &token).await
}

async fn flash(
    state: &AppState,
    rc: &RequestContext,
    sess: &Option<SessionContext>,
    message: &str,
) {
    if let Some(ctx) = sess.as_ref() {
        let _ = state
            .sessions
            .set_flash(&rc.logger, &ctx.session.id, message)
            .await;
    }
}
