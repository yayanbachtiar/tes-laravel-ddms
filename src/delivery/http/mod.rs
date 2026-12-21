//! Lapisan delivery HTTP: router, middleware, handler, view, dan template.

pub mod api_handler;
pub mod auth_handler;
pub mod context;
pub mod equipment_handler;
pub mod middleware;
pub mod response;
pub mod templates;
pub mod view;

use std::sync::Arc;

use axum::response::Response;
use axum::routing::{get, post};
use axum::{Router, middleware as axum_middleware};
use minijinja::Environment;

use crate::config::Config;
use crate::infrastructure::logging::Logger;
use crate::usecase::auth::AuthService;
use crate::usecase::equipment::EquipmentService;
use crate::usecase::session::SessionService;

/// State yang dibagikan ke seluruh handler: konfigurasi, layanan usecase,
/// template, dan logger aplikasi.
#[derive(Clone)]
pub struct AppState {
    pub cfg: Arc<Config>,
    pub auth: Arc<AuthService>,
    pub sessions: Arc<SessionService>,
    pub equipment: Arc<EquipmentService>,
    pub templates: Arc<Environment<'static>>,
    pub log: Logger,
}

/// Server HTTP aplikasi. Hanya berisi komposisi router dan middleware.
pub struct Server {
    state: AppState,
}

impl Server {
    pub fn new(
        cfg: Config,
        auth: Arc<AuthService>,
        sessions: Arc<SessionService>,
        equipment: Arc<EquipmentService>,
        log: Logger,
    ) -> Result<Self, String> {
        let templates = templates::build_env()?;
        Ok(Self {
            state: AppState {
                cfg: Arc::new(cfg),
                auth,
                sessions,
                equipment,
                templates: Arc::new(templates),
                log,
            },
        })
    }

    /// Mengembalikan router lengkap beserta seluruh lapisan middleware.
    pub fn router(&self) -> Router {
        let state = self.state.clone();
        Router::new()
            .route("/", get(root))
            .route(
                "/login",
                get(auth_handler::login_form).post(auth_handler::login_submit),
            )
            .route("/logout", post(auth_handler::logout))
            .route(
                "/equipment",
                get(equipment_handler::equipment_index).post(equipment_handler::equipment_store),
            )
            .route(
                "/equipment/create",
                get(equipment_handler::equipment_create),
            )
            .route(
                "/equipment/{id}",
                post(equipment_handler::equipment_update_or_delete)
                    .put(equipment_handler::equipment_update_direct)
                    .delete(equipment_handler::equipment_destroy_direct),
            )
            .route(
                "/equipment/{id}/edit",
                get(equipment_handler::equipment_edit),
            )
            .route("/api/equipment", get(api_handler::api_equipment_index))
            // Urutan layer: yang ditambahkan terakhir menjadi yang terluar.
            // request_logging -> session -> handler.
            .layer(axum_middleware::from_fn_with_state(
                state.clone(),
                middleware::session_middleware,
            ))
            .layer(axum_middleware::from_fn_with_state(
                state.clone(),
                middleware::request_logging_middleware,
            ))
            .with_state(state)
    }
}

async fn root() -> Response {
    response::redirect("/equipment")
}
