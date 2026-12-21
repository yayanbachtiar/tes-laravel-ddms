use std::sync::Arc;

use axum::Extension;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::AppState;
use super::context::{RequestInfo, SessionContext};
use super::response;
use crate::domain::errors::UseCaseError;
use crate::infrastructure::logging::{RequestContext, fields};
use crate::usecase::equipment::EquipmentQuery;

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
    Extension(rc): Extension<RequestContext>,
    Extension(info): Extension<Arc<RequestInfo>>,
    Extension(sess): Extension<Option<SessionContext>>,
    Query(query): Query<ApiQuery>,
) -> Response {
    let logged_in = sess.as_ref().map(|ctx| ctx.user.is_some()).unwrap_or(false);
    if !logged_in {
        rc.logger.named("security").warn(
            "unauthenticated api request",
            fields([
                ("event_action", json!("security.unauthenticated")),
                ("event_outcome", json!("denied")),
                ("reason", json!("unauthenticated")),
                ("http_request_method", json!(info.method)),
                ("http_request_path", json!(info.path)),
            ]),
        );
        return response::json_response(
            StatusCode::UNAUTHORIZED,
            json!({ "message": "Unauthenticated." }),
        );
    }

    let q = EquipmentQuery {
        search: query.search.unwrap_or_default(),
        category_id: query.category_id.unwrap_or_default(),
        status: query.status.unwrap_or_default(),
        page: query.page.unwrap_or_default(),
        per_page: query.per_page.unwrap_or_default(),
    };

    match state.equipment.search(&rc.logger, q).await {
        Ok(page) => {
            let crate::domain::equipment::EquipmentPage {
                items,
                meta,
                summary,
            } = page;
            response::json_response(
                StatusCode::OK,
                json!({ "data": items, "meta": meta, "summary": summary }),
            )
        }
        Err(UseCaseError::Validation(errs)) => {
            let mut errors = Map::new();
            for (field, message) in &errs.0 {
                errors.insert(field.clone(), Value::Array(vec![json!(message)]));
            }
            response::json_response(
                StatusCode::UNPROCESSABLE_ENTITY,
                json!({
                    "message": "Data yang diberikan tidak valid.",
                    "errors": Value::Object(errors),
                }),
            )
        }
        Err(_) => response::json_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            json!({ "message": "Terjadi kesalahan pada server." }),
        ),
    }
}
