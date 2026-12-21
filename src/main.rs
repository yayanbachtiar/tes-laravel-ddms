//! Entry point aplikasi Katalog Peralatan Kantor versi Rust.
//!
//! File ini hanya berisi komposisi dependensi (composition root): membaca
//! konfigurasi, menyiapkan logger, database, repository, usecase, dan server
//! HTTP, lalu menjalankan server sampai menerima sinyal berhenti.

use std::net::SocketAddr;
use std::sync::Arc;

use serde_json::json;

use katalog_peralatan::config::{Config, VERSION, load_config};
use katalog_peralatan::delivery::http::Server;
use katalog_peralatan::domain::repository::UserRepository;
use katalog_peralatan::infrastructure::logging::{Format, Level, LogConfig, Logger, fields};
use katalog_peralatan::infrastructure::persistence::category_repository::SqlCategoryRepository;
use katalog_peralatan::infrastructure::persistence::db::Db;
use katalog_peralatan::infrastructure::persistence::equipment_repository::SqlEquipmentRepository;
use katalog_peralatan::infrastructure::persistence::seeder::Seeder;
use katalog_peralatan::infrastructure::persistence::session_repository::SqlSessionRepository;
use katalog_peralatan::infrastructure::persistence::user_repository::SqlUserRepository;
use katalog_peralatan::infrastructure::security::BcryptHasher;
use katalog_peralatan::usecase::auth::AuthService;
use katalog_peralatan::usecase::equipment::EquipmentService;
use katalog_peralatan::usecase::ports::PasswordHasher;
use katalog_peralatan::usecase::session::SessionService;

#[tokio::main]
async fn main() {
    let flag = std::env::args()
        .skip(1)
        .find(|arg| arg.starts_with('-'))
        .unwrap_or_default();

    let cfg = load_config();
    let log = Logger::stdout(LogConfig {
        service: "katalog-peralatan".to_string(),
        version: VERSION.to_string(),
        environment: cfg.env.clone(),
        gcp_project: cfg.gcp_project.clone(),
        level: Level::parse(&cfg.log_level),
        format: Format::parse(&cfg.log_format),
    });

    if let Err(err) = run(cfg, log.clone(), &flag).await {
        log.named("server").error(
            "application stopped with error",
            fields([
                ("error_type", json!("fatal")),
                ("error_message", json!(err)),
            ]),
        );
        std::process::exit(1);
    }
}

async fn run(cfg: Config, log: Logger, flag: &str) -> Result<(), String> {
    let db_log = log.named("database");
    let db = match Db::connect(&cfg).await {
        Ok(db) => db,
        Err(err) => {
            db_log.error(
                "failed to connect to database",
                fields([
                    ("error_type", json!("db_error")),
                    ("error_message", json!(err.0)),
                    ("db_driver", json!(cfg.db_driver)),
                ]),
            );
            return Err(err.0);
        }
    };

    let hasher: Arc<dyn PasswordHasher> = Arc::new(BcryptHasher::new(cfg.bcrypt_cost));
    let seeder = Seeder::new(db.clone(), hasher.clone(), db_log.clone());

    match flag {
        "-fresh" | "--fresh" => {
            if let Err(err) = db.drop_all().await {
                db_log.error(
                    "database reset failed",
                    fields([
                        ("event_action", json!("database.refreshed")),
                        ("event_outcome", json!("failure")),
                        ("error_type", json!("db_error")),
                        ("error_message", json!(err.0)),
                    ]),
                );
                return Err(err.0);
            }
            run_migrate(&db, &db_log).await?;
            run_seed(&seeder, &db_log).await?;
            db_log.info(
                "database refreshed",
                fields([
                    ("event_action", json!("database.refreshed")),
                    ("event_outcome", json!("success")),
                    ("db_driver", json!(db.kind_str())),
                ]),
            );
            return Ok(());
        }
        "-migrate" | "--migrate" => return run_migrate(&db, &db_log).await,
        "-seed" | "--seed" => {
            run_migrate(&db, &db_log).await?;
            return run_seed(&seeder, &db_log).await;
        }
        _ => {}
    }

    // Mode server: migrasi otomatis, lalu seed hanya bila database masih kosong.
    run_migrate(&db, &db_log).await?;

    let user_repo = Arc::new(SqlUserRepository::new(db.clone()));
    let user_count = match user_repo.count().await {
        Ok(count) => count,
        Err(err) => {
            db_log.error(
                "failed to count users",
                fields([
                    ("error_type", json!("db_error")),
                    ("error_message", json!(err.0)),
                ]),
            );
            return Err(err.0);
        }
    };
    if user_count == 0 {
        run_seed(&seeder, &db_log).await?;
    }

    let category_repo = Arc::new(SqlCategoryRepository::new(db.clone()));
    let equipment_repo = Arc::new(SqlEquipmentRepository::new(db.clone()));
    let session_repo = Arc::new(SqlSessionRepository::new(db.clone()));

    let session_svc = Arc::new(SessionService::new(
        session_repo,
        cfg.session_lifetime_secs,
        cfg.remember_lifetime_secs,
    ));
    let auth_svc = Arc::new(AuthService::new(user_repo, session_svc.clone(), hasher));
    let equipment_svc = Arc::new(EquipmentService::new(equipment_repo, category_repo));

    let server_log = log.named("server");
    let server = Server::new(
        cfg.clone(),
        auth_svc,
        session_svc,
        equipment_svc,
        log.clone(),
    )
    .map_err(|err| {
        server_log.error(
            "failed to load templates",
            fields([
                ("error_type", json!("template_error")),
                ("error_message", json!(err)),
            ]),
        );
        err
    })?;

    let addr = cfg.addr.clone();
    let listen_url = format!("http://{}", display_addr(&addr));
    let listener = tokio::net::TcpListener::bind(bind_addr(&addr))
        .await
        .map_err(|err| {
            server_log.error(
                "failed to bind address",
                fields([
                    ("error_type", json!("server_error")),
                    ("error_message", json!(err.to_string())),
                    ("http_listen_addr", json!(listen_url)),
                ]),
            );
            format!("gagal bind {addr}: {err}")
        })?;

    server_log.info(
        "server started",
        fields([
            ("event_action", json!("server.started")),
            ("event_outcome", json!("success")),
            ("http_listen_addr", json!(listen_url)),
            ("db_driver", json!(db.kind_str())),
            ("log_level", json!(Level::parse(&cfg.log_level).as_str())),
            (
                "log_format",
                json!(match Format::parse(&cfg.log_format) {
                    Format::Json => "json",
                    Format::Text => "text",
                }),
            ),
        ]),
    );

    let serve_result = axum::serve(
        listener,
        server
            .router()
            .into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await;
    if let Err(err) = serve_result {
        server_log.error(
            "server stopped unexpectedly",
            fields([
                ("error_type", json!("server_error")),
                ("error_message", json!(err.to_string())),
            ]),
        );
        return Err(err.to_string());
    }

    server_log.info(
        "server stopped",
        fields([
            ("event_action", json!("server.stopped")),
            ("event_outcome", json!("success")),
        ]),
    );
    Ok(())
}

async fn run_migrate(db: &Db, db_log: &Logger) -> Result<(), String> {
    match db.migrate().await {
        Ok(()) => {
            db_log.info(
                "database migrated",
                fields([
                    ("event_action", json!("database.migrated")),
                    ("event_outcome", json!("success")),
                    ("db_driver", json!(db.kind_str())),
                ]),
            );
            Ok(())
        }
        Err(err) => {
            db_log.error(
                "database migration failed",
                fields([
                    ("event_action", json!("database.migrated")),
                    ("event_outcome", json!("failure")),
                    ("error_type", json!("db_error")),
                    ("error_message", json!(err.0)),
                    ("db_driver", json!(db.kind_str())),
                ]),
            );
            Err(err.0)
        }
    }
}

async fn run_seed(seeder: &Seeder, db_log: &Logger) -> Result<(), String> {
    match seeder.seed().await {
        Ok(()) => Ok(()),
        Err(err) => {
            db_log.error(
                "database seeding failed",
                fields([
                    ("event_action", json!("database.seeded")),
                    ("event_outcome", json!("failure")),
                    ("error_type", json!("db_error")),
                    ("error_message", json!(err.0)),
                ]),
            );
            Err(err.0)
        }
    }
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
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut term) => {
                tokio::select! {
                    _ = ctrl_c => {},
                    _ = term.recv() => {},
                }
            }
            Err(_) => ctrl_c.await,
        }
    }

    #[cfg(not(unix))]
    {
        ctrl_c.await;
    }
}
