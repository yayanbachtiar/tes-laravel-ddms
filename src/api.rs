use axum::Extension;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::AppState;
use crate::auth::SessionContext;
use crate::models::{EquipmentFilter, STATUS_AKTIF, STATUS_NONAKTIF};

#[derive(Debug, Default, Deserialize)]
pub struct ApiQuery {
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub category_id: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub per_page: Option<String>,
}

fn push_error(errors: &mut Map<String, Value>, field: &str, message: &str) {
    let entry = errors
        .entry(field.to_string())
        .or_insert_with(|| Value::Array(Vec::new()));
    if let Some(list) = entry.as_array_mut() {
        list.push(Value::String(message.to_string()));
    }
}

/// GET /api/equipment
///
/// Autentikasi memakai sesi login web yang sama. Request tanpa login ditolak
/// HTTP 401 dengan body {"message":"Unauthenticated."}.
///
/// Query string opsional:
/// - `search`      : cari pada kode atau nama (maks 100 karakter)
/// - `category_id` : filter kategori (harus id kategori yang ada)
/// - `status`      : aktif | nonaktif
/// - `page`        : halaman (default 1)
/// - `per_page`    : jumlah per halaman (default 8, maks 50)
pub async fn api_equipment_index(
    State(state): State<AppState>,
    Extension(sess): Extension<Option<SessionContext>>,
    Query(query): Query<ApiQuery>,
) -> Response {
    let logged_in = sess.as_ref().map(|ctx| ctx.user.is_some()).unwrap_or(false);
    if !logged_in {
        return (
            StatusCode::UNAUTHORIZED,
            axum::Json(json!({ "message": "Unauthenticated." })),
        )
            .into_response();
    }

    let mut errors: Map<String, Value> = Map::new();

    let search = query.search.as_deref().unwrap_or("").trim().to_string();
    if search.chars().count() > 100 {
        push_error(&mut errors, "search", "Pencarian maksimal 100 karakter.");
    }

    let mut category_id: Option<i64> = None;
    let raw_category = query
        .category_id
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_string();
    if !raw_category.is_empty() {
        let valid = match raw_category.parse::<i64>() {
            Ok(id) if id > 0 => state.db.category_exists(id).await.unwrap_or(false),
            _ => false,
        };
        if valid {
            category_id = raw_category.parse::<i64>().ok();
        } else {
            push_error(
                &mut errors,
                "category_id",
                "Kategori yang dipilih tidak valid.",
            );
        }
    }

    let status = query.status.as_deref().unwrap_or("").trim().to_string();
    if !status.is_empty() && status != STATUS_AKTIF && status != STATUS_NONAKTIF {
        push_error(&mut errors, "status", "Status harus aktif atau nonaktif.");
    }

    let mut page: i64 = 1;
    let raw_page = query.page.as_deref().unwrap_or("").trim().to_string();
    if !raw_page.is_empty() {
        match raw_page.parse::<i64>() {
            Ok(n) if n >= 1 => page = n,
            _ => push_error(&mut errors, "page", "Halaman minimal 1."),
        }
    }

    let mut per_page: i64 = 8;
    let raw_per_page = query.per_page.as_deref().unwrap_or("").trim().to_string();
    if !raw_per_page.is_empty() {
        match raw_per_page.parse::<i64>() {
            Ok(n) if (1..=50).contains(&n) => per_page = n,
            _ => push_error(
                &mut errors,
                "per_page",
                "Jumlah per halaman antara 1 sampai 50.",
            ),
        }
    }

    if !errors.is_empty() {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            axum::Json(json!({
                "message": "Data yang diberikan tidak valid.",
                "errors": Value::Object(errors),
            })),
        )
            .into_response();
    }

    let filter = EquipmentFilter {
        search,
        category_id,
        status,
        page,
        per_page,
    };

    match state.db.list_equipment(&filter).await {
        Ok((items, meta, summary)) => axum::Json(json!({
            "data": items,
            "meta": meta,
            "summary": summary,
        }))
        .into_response(),
        Err(err) => {
            eprintln!("db: {err}");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(json!({ "message": "Terjadi kesalahan pada server." })),
            )
                .into_response()
        }
    }
}
