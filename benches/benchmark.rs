//! Benchmark HTTP end-to-end (router → middleware → handler → SQLite in-memory).
//!
//! Jalankan dengan:
//! ```bash
//! cargo bench --bench benchmark
//! ```
//! Skenario yang diukur sama dengan `internal/delivery/http/bench_test.go`
//! pada versi Go agar hasil keduanya bisa dibandingkan.

use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use http_body_util::BodyExt;
use tower::ServiceExt;

use katalog_peralatan::config::{Config, VERSION};
use katalog_peralatan::delivery::http::Server;
use katalog_peralatan::infrastructure::logging::{Format, Level, LogConfig, Logger};
use katalog_peralatan::infrastructure::persistence::category_repository::SqlCategoryRepository;
use katalog_peralatan::infrastructure::persistence::db::{BindValue, Db, get_col};
use katalog_peralatan::infrastructure::persistence::equipment_repository::SqlEquipmentRepository;
use katalog_peralatan::infrastructure::persistence::seeder::Seeder;
use katalog_peralatan::infrastructure::persistence::session_repository::SqlSessionRepository;
use katalog_peralatan::infrastructure::persistence::user_repository::SqlUserRepository;
use katalog_peralatan::infrastructure::security::BcryptHasher;
use katalog_peralatan::usecase::auth::AuthService;
use katalog_peralatan::usecase::equipment::EquipmentService;
use katalog_peralatan::usecase::ports::PasswordHasher;
use katalog_peralatan::usecase::session::SessionService;

struct BenchApp {
    router: Router,
    db: Db,
    cookie: String,
    csrf: String,
}

struct Resp {
    status: StatusCode,
    body: String,
    set_cookies: Vec<String>,
}

async fn send(
    router: &Router,
    method: Method,
    path: &str,
    form: Option<&str>,
    cookie: Option<&str>,
    headers: &[(&str, &str)],
) -> Resp {
    let mut builder = Request::builder().method(method).uri(path);
    if let Some(cookie) = cookie {
        builder = builder.header(header::COOKIE, cookie);
    }
    for (key, value) in headers {
        builder = builder.header(*key, *value);
    }
    let body = match form {
        Some(form) => {
            builder = builder.header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
            Body::from(form.to_string())
        }
        None => Body::empty(),
    };
    let response = router
        .clone()
        .oneshot(builder.body(body).expect("request valid"))
        .await
        .expect("response");
    let status = response.status();
    let set_cookies = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .map(str::to_string)
        .collect();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body response")
        .to_bytes();
    Resp {
        status,
        body: String::from_utf8_lossy(&bytes).to_string(),
        set_cookies,
    }
}

fn cookie_pair(set_cookies: &[String], name: &str) -> Option<String> {
    set_cookies.iter().find_map(|raw| {
        let pair = raw.split(';').next()?.trim();
        let (key, value) = pair.split_once('=')?;
        if key.trim() == name && !value.trim().is_empty() {
            Some(format!("{key}={value}"))
        } else {
            None
        }
    })
}

fn extract_attr(body: &str, marker: &str) -> Option<String> {
    let start = body.find(marker)? + marker.len();
    let rest = &body[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

async fn setup() -> BenchApp {
    let mut cfg = Config::for_tests();
    cfg.env = "bench".to_string();
    cfg.log_level = "error".to_string();

    let db = Db::connect(&cfg).await.expect("koneksi sqlite in-memory");
    db.migrate().await.expect("migrate");

    let log = Logger::new(
        LogConfig {
            service: "katalog-peralatan".to_string(),
            version: VERSION.to_string(),
            environment: "bench".to_string(),
            gcp_project: None,
            level: Level::Error,
            format: Format::Json,
        },
        Box::new(std::io::sink()),
    );

    let hasher: Arc<dyn PasswordHasher> = Arc::new(BcryptHasher::new(cfg.bcrypt_cost));
    let seeder = Seeder::new(db.clone(), hasher.clone(), log.named("database"));
    seeder.seed().await.expect("seed");

    let users = Arc::new(SqlUserRepository::new(db.clone()));
    let categories = Arc::new(SqlCategoryRepository::new(db.clone()));
    let equipment_repo = Arc::new(SqlEquipmentRepository::new(db.clone()));
    let sessions = Arc::new(SqlSessionRepository::new(db.clone()));

    let session_svc = Arc::new(SessionService::new(
        sessions,
        cfg.session_lifetime_secs,
        cfg.remember_lifetime_secs,
    ));
    let auth_svc = Arc::new(AuthService::new(users, session_svc.clone(), hasher));
    let equipment_svc = Arc::new(EquipmentService::new(equipment_repo, categories));

    let server = Server::new(cfg.clone(), auth_svc, session_svc, equipment_svc, log)
        .expect("server terbentuk");
    let router = server.router();

    // Login admin sekali di luar pengukuran untuk mendapatkan cookie sesi dan
    // token CSRF yang dipakai benchmark terautentikasi.
    let resp = send(&router, Method::GET, "/login", None, None, &[]).await;
    let csrf = extract_attr(&resp.body, "name=\"csrf-token\" content=\"")
        .expect("token CSRF login tidak ditemukan");
    let guest_cookie =
        cookie_pair(&resp.set_cookies, &cfg.cookie_name).expect("cookie sesi tamu tidak ditemukan");
    let form = format!(
        "_token={}&email=admin%40example.com&password=password",
        urlencoding::encode(&csrf)
    );
    let resp = send(
        &router,
        Method::POST,
        "/login",
        Some(&form),
        Some(&guest_cookie),
        &[],
    )
    .await;
    assert_eq!(resp.status, StatusCode::FOUND, "login admin harus redirect");
    let login_cookie = cookie_pair(&resp.set_cookies, &cfg.cookie_name)
        .expect("cookie sesi login tidak ditemukan");
    let session_id = login_cookie
        .split_once('=')
        .map(|(_, value)| value.to_string())
        .unwrap_or_default();
    let row = db
        .fetch_one(
            "SELECT csrf_token FROM sessions WHERE id = ?",
            &[BindValue::Text(session_id)],
        )
        .await
        .expect("ambil token CSRF sesi");
    let csrf: String = get_col(&row, "csrf_token").expect("kolom csrf_token");

    BenchApp {
        router,
        db,
        cookie: login_cookie,
        csrf,
    }
}

fn print_row(name: &str, latencies: &[Duration]) {
    let mut sorted = latencies.to_vec();
    sorted.sort();
    let count = sorted.len();
    let total_secs: f64 = sorted.iter().map(|d| d.as_secs_f64()).sum();
    let mean_us = total_secs * 1_000_000.0 / count as f64;
    let p50_us = sorted[count / 2].as_secs_f64() * 1_000_000.0;
    let p95_us = sorted[(count * 95) / 100].as_secs_f64() * 1_000_000.0;
    let rps = count as f64 / total_secs;
    println!("{name:<24} {count:>7}  {mean_us:>9.1}  {p50_us:>9.1}  {p95_us:>9.1}  {rps:>10.0}");
}

async fn bench<F, Fut>(name: &str, iterations: usize, mut run: F)
where
    F: FnMut(usize) -> Fut,
    Fut: std::future::Future<Output = ()>,
{
    let warmup = (iterations / 10).max(1);
    let mut seq = 0usize;
    for _ in 0..warmup {
        run(seq).await;
        seq += 1;
    }
    let mut latencies = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let start = Instant::now();
        run(seq).await;
        latencies.push(start.elapsed());
        seq += 1;
    }
    print_row(name, &latencies);
}

async fn run() {
    let app = setup().await;
    let router = app.router.clone();
    let cookie = app.cookie.clone();
    let csrf = app.csrf.clone();

    println!("Rust benchmark (release, SQLite in-memory, request berurutan)");
    println!(
        "{:<24} {:>7}  {:>9}  {:>9}  {:>9}  {:>10}",
        "skenario", "iterasi", "mean_us", "p50_us", "p95_us", "req/s"
    );
    println!("{}", "-".repeat(78));

    // GET /login (membuat sesi tamu + render template)
    {
        let router = router.clone();
        bench("GET /login", 2000, move |_| {
            let router = router.clone();
            async move {
                let resp = send(&router, Method::GET, "/login", None, None, &[]).await;
                assert_eq!(resp.status, StatusCode::OK);
                std::hint::black_box(resp.body.len());
            }
        })
        .await;
    }

    // GET /equipment sebagai admin yang login
    {
        let router = router.clone();
        let cookie = cookie.clone();
        bench("GET /equipment", 2000, move |_| {
            let router = router.clone();
            let cookie = cookie.clone();
            async move {
                let resp = send(&router, Method::GET, "/equipment", None, Some(&cookie), &[]).await;
                assert_eq!(resp.status, StatusCode::OK);
                std::hint::black_box(resp.body.len());
            }
        })
        .await;
    }

    // GET /api/equipment (daftar default 8 baris)
    {
        let router = router.clone();
        let cookie = cookie.clone();
        bench("GET /api/equipment", 2000, move |_| {
            let router = router.clone();
            let cookie = cookie.clone();
            async move {
                let resp = send(
                    &router,
                    Method::GET,
                    "/api/equipment",
                    None,
                    Some(&cookie),
                    &[("Accept", "application/json")],
                )
                .await;
                assert_eq!(resp.status, StatusCode::OK);
                std::hint::black_box(resp.body.len());
            }
        })
        .await;
    }

    // GET /api/equipment?search=laptop&status=aktif
    {
        let router = router.clone();
        let cookie = cookie.clone();
        bench("GET /api/equipment?filter", 2000, move |_| {
            let router = router.clone();
            let cookie = cookie.clone();
            async move {
                let resp = send(
                    &router,
                    Method::GET,
                    "/api/equipment?search=laptop&status=aktif",
                    None,
                    Some(&cookie),
                    &[("Accept", "application/json")],
                )
                .await;
                assert_eq!(resp.status, StatusCode::OK);
                std::hint::black_box(resp.body.len());
            }
        })
        .await;
    }

    // POST /equipment (tambah peralatan sebagai admin); baris dihapus di luar
    // area pengukuran agar ukuran tabel stabil.
    {
        let router = router.clone();
        let cookie = cookie.clone();
        let csrf = csrf.clone();
        let db = app.db.clone();
        let mut latencies = Vec::with_capacity(500);
        for i in 0..500usize {
            let code = format!("BENCH-{i:06}");
            let form = format!(
                "_token={csrf}&code={code}&name=Peralatan+Benchmark&category_id=1&status=aktif"
            );
            let start = Instant::now();
            let resp = send(
                &router,
                Method::POST,
                "/equipment",
                Some(&form),
                Some(&cookie),
                &[],
            )
            .await;
            latencies.push(start.elapsed());
            assert_eq!(resp.status, StatusCode::FOUND);
            let _ = sqlx::query("DELETE FROM equipment WHERE code = ?")
                .bind(&code)
                .execute(&db.pool)
                .await;
        }
        print_row("POST /equipment", &latencies);
    }
}

fn main() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime tokio");
    runtime.block_on(run());
}
