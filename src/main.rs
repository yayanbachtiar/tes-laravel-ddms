mod api;
mod auth;
mod config;
mod db;
mod models;
mod templates;
mod validate;
mod web;

#[cfg(test)]
mod tests;

use std::sync::Arc;

use axum::Router;
use axum::extract::{Request, State};
use axum::http::HeaderValue;
use axum::http::header::SET_COOKIE;
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::{get, post};
use minijinja::Environment;

use crate::auth::{SessionContext, cookie_header, cookie_value, expiry_string, new_token};
use crate::config::{Config, load_config};
use crate::db::Db;
use crate::models::Session;

/// State yang dibagi ke seluruh handler: konfigurasi, database, dan template.
#[derive(Clone)]
pub struct AppState {
    pub cfg: Arc<Config>,
    pub db: Db,
    pub env: Arc<Environment<'static>>,
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/", get(|| async { auth::redirect("/equipment") }))
        .route("/login", get(web::login_form).post(web::login_submit))
        .route("/logout", post(web::logout))
        .route(
            "/equipment",
            get(web::equipment_index).post(web::equipment_store),
        )
        .route("/equipment/create", get(web::equipment_create))
        .route(
            "/equipment/{id}",
            post(web::equipment_update_or_delete)
                .put(web::equipment_update_direct)
                .delete(web::equipment_destroy_direct),
        )
        .route("/equipment/{id}/edit", get(web::equipment_edit))
        .route("/api/equipment", get(api::api_equipment_index))
        .layer(middleware::from_fn_with_state(state.clone(), load_session))
        .with_state(state)
}

/// Middleware yang memuat sesi dari cookie (atau membuat sesi tamu untuk
/// halaman web) lalu menaruhnya di request extensions.
async fn load_session(State(state): State<AppState>, mut req: Request, next: Next) -> Response {
    let is_api = req.uri().path().starts_with("/api/");
    let mut ctx: Option<SessionContext> = None;

    if let Some(id) = cookie_value(req.headers(), &state.cfg.cookie_name) {
        if let Ok(Some((session, user))) = state.db.session_with_user(&id).await {
            ctx = Some(SessionContext { session, user });
        }
    }

    let mut new_cookie: Option<String> = None;
    if ctx.is_none() && !is_api {
        let session = Session {
            id: new_token(),
            user_id: None,
            csrf_token: new_token(),
            flash_success: None,
            intended_url: None,
            expires_at: expiry_string(&state.cfg, false),
        };
        if state.db.create_session(&session).await.is_ok() {
            new_cookie = Some(session.id.clone());
            ctx = Some(SessionContext {
                session,
                user: None,
            });
        }
    }

    req.extensions_mut().insert(ctx);
    let mut res = next.run(req).await;
    if let Some(id) = new_cookie {
        let cookie = cookie_header(&state.cfg.cookie_name, &id, None);
        if let Ok(value) = HeaderValue::from_str(&cookie) {
            res.headers_mut().append(SET_COOKIE, value);
        }
    }
    res
}

fn display_addr(addr: &str) -> String {
    if addr.starts_with(':') {
        format!("localhost{addr}")
    } else {
        addr.to_string()
    }
}

/// Alamat untuk bind: ":8080" diartikan sebagai "0.0.0.0:8080".
fn bind_addr(addr: &str) -> String {
    if addr.starts_with(':') {
        format!("0.0.0.0{addr}")
    } else {
        addr.to_string()
    }
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}

#[tokio::main]
async fn main() {
    let flag = std::env::args()
        .skip(1)
        .find(|arg| arg.starts_with('-'))
        .unwrap_or_default();

    let cfg = load_config();

    let db = match Db::connect(&cfg).await {
        Ok(db) => db,
        Err(err) => {
            eprintln!("database: {err}");
            std::process::exit(1);
        }
    };

    match flag.as_str() {
        "-fresh" | "--fresh" => {
            let result = async {
                db.drop_all().await?;
                db.migrate().await?;
                db.seed(cfg.bcrypt_cost).await
            }
            .await;
            if let Err(err) = result {
                eprintln!("fresh gagal: {err}");
                std::process::exit(1);
            }
            println!("Database di-fresh: tabel dibuat ulang dan data awal di-seed.");
            return;
        }
        "-migrate" | "--migrate" => {
            if let Err(err) = db.migrate().await {
                eprintln!("migrasi gagal: {err}");
                std::process::exit(1);
            }
            println!("Migrasi selesai.");
            return;
        }
        "-seed" | "--seed" => {
            let result = async {
                db.migrate().await?;
                db.seed(cfg.bcrypt_cost).await
            }
            .await;
            if let Err(err) = result {
                eprintln!("seed gagal: {err}");
                std::process::exit(1);
            }
            println!("Seeder selesai.");
            return;
        }
        _ => {}
    }

    if let Err(err) = db.migrate().await {
        eprintln!("migrasi gagal: {err}");
        std::process::exit(1);
    }
    let users = db.count_users().await.unwrap_or(0);
    if users == 0 {
        if let Err(err) = db.seed(cfg.bcrypt_cost).await {
            eprintln!("seed gagal: {err}");
            std::process::exit(1);
        }
        println!(
            "Database kosong terdeteksi: data awal (kategori, akun uji, peralatan) telah di-seed."
        );
    }

    let addr = cfg.addr.clone();
    let app_name = cfg.app_name.clone();
    let driver = cfg.db_driver.clone();

    let state = AppState {
        cfg: Arc::new(cfg),
        db,
        env: Arc::new(templates::build_env()),
    };
    let router = build_router(state);

    let listener = match tokio::net::TcpListener::bind(bind_addr(&addr)).await {
        Ok(listener) => listener,
        Err(err) => {
            eprintln!("gagal bind {addr}: {err}");
            std::process::exit(1);
        }
    };
    println!(
        "{app_name} berjalan di http://{} (database: {driver})",
        display_addr(&addr)
    );

    if let Err(err) = axum::serve(listener, router)
        .with_graceful_shutdown(shutdown_signal())
        .await
    {
        eprintln!("server: {err}");
    }
}
