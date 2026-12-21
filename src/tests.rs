use std::collections::HashMap;
use std::io::Write;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::config::{Config, VERSION};
use crate::delivery::http::Server;
use crate::domain::equipment::{
    ApiEquipment, Equipment, EquipmentFilter, EquipmentInput, STATUS_AKTIF, STATUS_NONAKTIF,
};
use crate::domain::repository::{CategoryRepository, EquipmentRepository};
use crate::domain::user::User;
use crate::infrastructure::logging::{Format, Level, LogConfig, Logger};
use crate::infrastructure::persistence::category_repository::SqlCategoryRepository;
use crate::infrastructure::persistence::db::{BindValue, Db, get_col};
use crate::infrastructure::persistence::equipment_repository::SqlEquipmentRepository;
use crate::infrastructure::persistence::seeder::Seeder;
use crate::infrastructure::persistence::session_repository::SqlSessionRepository;
use crate::infrastructure::persistence::user_repository::SqlUserRepository;
use crate::infrastructure::security::BcryptHasher;
use crate::usecase::auth::AuthService;
use crate::usecase::equipment::EquipmentService;
use crate::usecase::ports::PasswordHasher;
use crate::usecase::session::SessionService;

// ---- Harness pengujian ----

/// Menampung baris log dari server uji (aman antar thread).
#[derive(Clone, Default)]
struct SharedBuffer(Arc<Mutex<Vec<u8>>>);

impl Write for SharedBuffer {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl SharedBuffer {
    fn string(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap_or_default()
    }

    fn entries(&self) -> Vec<Value> {
        let raw = self.string();
        let raw = raw.trim();
        if raw.is_empty() {
            return Vec::new();
        }
        raw.lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| {
                serde_json::from_str(line).unwrap_or_else(|err| {
                    panic!("baris log bukan JSON valid: {err}; baris: {line}")
                })
            })
            .collect()
    }
}

#[derive(Clone)]
struct TestApp {
    router: Router,
    db: Db,
    logs: SharedBuffer,
    log: Logger,
    hasher: Arc<dyn PasswordHasher>,
    equipment_repo: Arc<SqlEquipmentRepository>,
    categories: Arc<SqlCategoryRepository>,
}

async fn test_app() -> TestApp {
    let cfg = Config::for_tests();
    let db = Db::connect(&cfg).await.expect("koneksi sqlite in-memory");
    db.migrate().await.expect("migrate");

    let logs = SharedBuffer::default();
    let log = Logger::new(
        LogConfig {
            service: "katalog-peralatan".to_string(),
            version: VERSION.to_string(),
            environment: "test".to_string(),
            gcp_project: None,
            level: Level::Debug,
            format: Format::Json,
        },
        Box::new(logs.clone()),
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
    let auth_svc = Arc::new(AuthService::new(users, session_svc.clone(), hasher.clone()));
    let equipment_svc = Arc::new(EquipmentService::new(
        equipment_repo.clone(),
        categories.clone(),
    ));

    let server = Server::new(cfg, auth_svc, session_svc, equipment_svc, log.clone())
        .expect("server terbentuk");

    TestApp {
        router: server.router(),
        db,
        logs,
        log,
        hasher,
        equipment_repo,
        categories,
    }
}

struct TestResponse {
    status: StatusCode,
    location: Option<String>,
    request_id: Option<String>,
    body: String,
}

struct TestClient {
    app: TestApp,
    cookies: HashMap<String, String>,
}

impl TestClient {
    fn new(app: TestApp) -> Self {
        Self {
            app,
            cookies: HashMap::new(),
        }
    }

    async fn send(
        &mut self,
        method: Method,
        path: &str,
        form: Option<&[(&str, &str)]>,
    ) -> TestResponse {
        self.send_with_headers(method, path, form, &[]).await
    }

    async fn send_with_headers(
        &mut self,
        method: Method,
        path: &str,
        form: Option<&[(&str, &str)]>,
        extra_headers: &[(&str, &str)],
    ) -> TestResponse {
        let mut builder = Request::builder().method(method).uri(path);
        if !self.cookies.is_empty() {
            let cookie = self
                .cookies
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("; ");
            builder = builder.header(header::COOKIE, cookie);
        }
        for (key, value) in extra_headers {
            builder = builder.header(*key, *value);
        }
        let body = match form {
            Some(pairs) => {
                builder = builder.header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
                Body::from(serde_urlencoded::to_string(pairs).expect("encode form"))
            }
            None => Body::empty(),
        };

        let request = builder.body(body).expect("request valid");
        let response = self
            .app
            .router
            .clone()
            .oneshot(request)
            .await
            .expect("response");

        let status = response.status();
        let location = response
            .headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let request_id = response
            .headers()
            .get("x-request-id")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let set_cookies: Vec<String> = response
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .map(str::to_string)
            .collect();

        for cookie in &set_cookies {
            let Some((pair, attrs)) = cookie.split_once(';') else {
                continue;
            };
            let Some((name, value)) = pair.split_once('=') else {
                continue;
            };
            let name = name.trim();
            let value = value.trim();
            if value.is_empty() || attrs.to_lowercase().contains("max-age=0") {
                self.cookies.remove(name);
            } else {
                self.cookies.insert(name.to_string(), value.to_string());
            }
        }

        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("body response")
            .to_bytes();
        TestResponse {
            status,
            location,
            request_id,
            body: String::from_utf8_lossy(&bytes).to_string(),
        }
    }

    async fn get(&mut self, path: &str) -> TestResponse {
        self.send(Method::GET, path, None).await
    }

    async fn post(&mut self, path: &str, pairs: &[(&str, &str)]) -> TestResponse {
        self.send(Method::POST, path, Some(pairs)).await
    }

    /// Mengambil token CSRF dari halaman yang dirender.
    async fn csrf(&mut self, path: &str) -> String {
        let resp = self.get(path).await;
        assert_eq!(resp.status, StatusCode::OK, "GET {path} harus 200");
        extract_attr(&resp.body, "name=\"csrf-token\" content=\"")
            .or_else(|| extract_attr(&resp.body, "name=\"_token\" value=\""))
            .unwrap_or_else(|| panic!("token CSRF tidak ditemukan pada {path}"))
    }

    async fn login(&mut self, email: &str, password: &str) -> TestResponse {
        let token = self.csrf("/login").await;
        let pairs = [
            ("_token", token.as_str()),
            ("email", email),
            ("password", password),
        ];
        self.post("/login", &pairs).await
    }

    async fn must_login(&mut self, email: &str, password: &str) {
        let resp = self.login(email, password).await;
        assert_eq!(
            resp.status,
            StatusCode::FOUND,
            "login {email} harus redirect, dapat {} ({})",
            resp.status,
            resp.body
        );
        assert_eq!(resp.location.as_deref(), Some("/equipment"));
    }

    /// Mengirim form POST dengan token CSRF yang diambil dari token_page.
    async fn submit_form(
        &mut self,
        path: &str,
        token_page: &str,
        pairs: &[(&str, &str)],
    ) -> TestResponse {
        let token = self.csrf(token_page).await;
        let mut all: Vec<(&str, &str)> = vec![("_token", token.as_str())];
        all.extend_from_slice(pairs);
        self.post(path, &all).await
    }
}

fn extract_attr(body: &str, marker: &str) -> Option<String> {
    let start = body.find(marker)? + marker.len();
    let rest = &body[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

async fn count_equipment(app: &TestApp, code: &str) -> i64 {
    let row = app
        .db
        .fetch_one(
            "SELECT COUNT(*) AS n FROM equipment WHERE code = ?",
            &[BindValue::Text(code.to_string())],
        )
        .await
        .expect("hitung equipment");
    get_col(&row, "n").expect("kolom n")
}

async fn equipment_by_code(app: &TestApp, code: &str) -> Option<Equipment> {
    let row = app
        .db
        .fetch_optional(
            "SELECT id FROM equipment WHERE code = ?",
            &[BindValue::Text(code.to_string())],
        )
        .await
        .expect("cari equipment");
    let id: i64 = get_col(&row?, "id").expect("kolom id");
    app.equipment_repo
        .find_by_id(id)
        .await
        .expect("ambil equipment")
}

async fn category_id(app: &TestApp, name: &str) -> i64 {
    let row = app
        .db
        .fetch_one(
            "SELECT id FROM categories WHERE name = ?",
            &[BindValue::Text(name.to_string())],
        )
        .await
        .expect("cari kategori");
    get_col(&row, "id").expect("kolom id")
}

fn parse_json(body: &str) -> Value {
    serde_json::from_str(body).unwrap_or_else(|e| panic!("JSON tidak valid: {e}; body: {body}"))
}

fn find_log<'a>(entries: &'a [Value], pred: impl Fn(&Value) -> bool) -> Option<&'a Value> {
    entries.iter().find(|entry| pred(entry))
}

// ---- Data awal & halaman ----

#[tokio::test]
async fn test_seed_data_awal() {
    let app = test_app().await;

    let categories = app.categories.list().await.expect("kategori");
    assert_eq!(categories.len(), 4);

    let row = app
        .db
        .fetch_one("SELECT COUNT(*) AS n FROM users", &[])
        .await
        .unwrap();
    let users: i64 = get_col(&row, "n").unwrap();
    assert_eq!(users, 2);

    let row = app
        .db
        .fetch_one("SELECT COUNT(*) AS n FROM equipment", &[])
        .await
        .unwrap();
    let total: i64 = get_col(&row, "n").unwrap();
    assert_eq!(total, 8);

    // Seeder idempoten: dijalankan ulang tidak menggandakan data.
    let seeder = Seeder::new(
        app.db.clone(),
        app.hasher.clone(),
        app.log.named("database"),
    );
    seeder.seed().await.expect("seed ulang");
    let row = app
        .db
        .fetch_one("SELECT COUNT(*) AS n FROM equipment", &[])
        .await
        .unwrap();
    let total: i64 = get_col(&row, "n").unwrap();
    assert_eq!(total, 8);
}

#[tokio::test]
async fn test_halaman_login_dapat_dibuka() {
    let app = test_app().await;
    let mut c = TestClient::new(app);

    let resp = c.get("/login").await;
    assert_eq!(resp.status, StatusCode::OK);
    assert!(resp.body.contains("Selamat datang"));
    assert!(resp.body.contains("admin@example.com"));
}

#[tokio::test]
async fn test_pengguna_belum_login_diarahkan_ke_login() {
    let app = test_app().await;
    let mut c = TestClient::new(app);

    let resp = c.get("/equipment").await;
    assert_eq!(resp.status, StatusCode::FOUND);
    assert_eq!(resp.location.as_deref(), Some("/login"));
}

#[tokio::test]
async fn test_admin_dapat_login_dan_logout() {
    let app = test_app().await;
    let mut c = TestClient::new(app);

    let resp = c.login("admin@example.com", "password").await;
    assert_eq!(resp.status, StatusCode::FOUND);
    assert_eq!(resp.location.as_deref(), Some("/equipment"));

    let index = c.get("/equipment").await;
    assert_eq!(index.status, StatusCode::OK);
    assert!(index.body.contains("Daftar Peralatan"));
    assert!(index.body.contains(">Admin<"));
    assert!(index.body.contains("Tambah Peralatan"));

    let logout = c.submit_form("/logout", "/equipment", &[]).await;
    assert_eq!(logout.status, StatusCode::FOUND);
    assert_eq!(logout.location.as_deref(), Some("/login"));

    let after = c.get("/equipment").await;
    assert_eq!(after.status, StatusCode::FOUND);
    assert_eq!(after.location.as_deref(), Some("/login"));
}

#[tokio::test]
async fn test_login_dengan_password_salah_ditolak() {
    let app = test_app().await;
    let mut c = TestClient::new(app);

    let resp = c.login("viewer@example.com", "password-salah").await;
    assert_eq!(resp.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(resp.body.contains("Email atau password salah."));
    assert!(resp.body.contains("value=\"viewer@example.com\""));

    let after = c.get("/equipment").await;
    assert_eq!(after.status, StatusCode::FOUND);
    assert_eq!(after.location.as_deref(), Some("/login"));
}

#[tokio::test]
async fn test_login_tanpa_token_csrf_ditolak() {
    let app = test_app().await;
    let mut c = TestClient::new(app);

    let _ = c.get("/login").await; // membuat sesi tamu + cookie
    let resp = c
        .post(
            "/login",
            &[("email", "admin@example.com"), ("password", "password")],
        )
        .await;
    assert_eq!(resp.status.as_u16(), 419);
}

#[tokio::test]
async fn test_admin_dapat_membuka_form_tambah_dan_ubah() {
    let app = test_app().await;
    let mut c = TestClient::new(app.clone());
    c.must_login("admin@example.com", "password").await;

    let create = c.get("/equipment/create").await;
    assert_eq!(create.status, StatusCode::OK);
    assert!(create.body.contains("Tambah Peralatan"));
    assert!(create.body.contains("Elektronik"));
    assert!(create.body.contains("Simpan Peralatan"));

    let eq = equipment_by_code(&app, "ELK-001")
        .await
        .expect("ELK-001 ada");
    let edit = c.get(&format!("/equipment/{}/edit", eq.id)).await;
    assert_eq!(edit.status, StatusCode::OK);
    assert!(edit.body.contains("Ubah Peralatan"));
    assert!(edit.body.contains(&eq.code));
    assert!(edit.body.contains("Simpan Perubahan"));
}

#[tokio::test]
async fn test_viewer_dapat_melihat_daftar_peralatan() {
    let app = test_app().await;
    let mut c = TestClient::new(app);
    c.must_login("viewer@example.com", "password").await;

    let resp = c.get("/equipment").await;
    assert_eq!(resp.status, StatusCode::OK);
    assert!(resp.body.contains("Daftar Peralatan"));
    assert!(resp.body.contains("viewer"));
    assert!(!resp.body.contains("Tambah Peralatan"));
    assert!(!resp.body.contains("id=\"delete-modal\""));
}

// ---- Tes wajib 1: viewer ditolak di backend ----

#[tokio::test]
async fn test_viewer_tidak_dapat_mengubah_data_melalui_backend() {
    let app = test_app().await;
    let cat_id = category_id(&app, "Elektronik").await.to_string();

    let mut viewer = TestClient::new(app.clone());
    viewer.must_login("viewer@example.com", "password").await;

    // Viewer tidak dapat menambah data.
    let resp = viewer
        .submit_form(
            "/equipment",
            "/equipment",
            &[
                ("code", "ELK-100"),
                ("name", "Laptop Uji"),
                ("category_id", &cat_id),
                ("status", STATUS_AKTIF),
            ],
        )
        .await;
    assert_eq!(resp.status, StatusCode::FORBIDDEN);
    assert_eq!(count_equipment(&app, "ELK-100").await, 0);

    // Viewer tetap ditolak 403 meskipun payload tidak valid.
    let resp = viewer.submit_form("/equipment", "/equipment", &[]).await;
    assert_eq!(resp.status, StatusCode::FORBIDDEN);

    // Viewer tidak dapat membuka form tambah/ubah.
    assert_eq!(
        viewer.get("/equipment/create").await.status,
        StatusCode::FORBIDDEN
    );
    let eq = equipment_by_code(&app, "ELK-001")
        .await
        .expect("ELK-001 ada");
    assert_eq!(
        viewer
            .get(&format!("/equipment/{}/edit", eq.id))
            .await
            .status,
        StatusCode::FORBIDDEN
    );

    // Viewer tidak dapat mengubah data.
    let resp = viewer
        .submit_form(
            &format!("/equipment/{}", eq.id),
            "/equipment",
            &[
                ("_method", "PUT"),
                ("code", &eq.code),
                ("name", "Nama Diubah Viewer"),
                ("category_id", &cat_id),
                ("status", STATUS_AKTIF),
            ],
        )
        .await;
    assert_eq!(resp.status, StatusCode::FORBIDDEN);
    let after = equipment_by_code(&app, "ELK-001")
        .await
        .expect("ELK-001 ada");
    assert_eq!(after.name, "Laptop Lenovo ThinkPad");

    // Viewer tidak dapat menghapus data.
    let resp = viewer
        .submit_form(
            &format!("/equipment/{}", eq.id),
            "/equipment",
            &[("_method", "DELETE")],
        )
        .await;
    assert_eq!(resp.status, StatusCode::FORBIDDEN);
    assert_eq!(count_equipment(&app, "ELK-001").await, 1);
}

// ---- Tes wajib 2: kode duplikat ditolak ----

#[tokio::test]
async fn test_penambahan_dengan_kode_duplikat_ditolak() {
    let app = test_app().await;
    let cat_id = category_id(&app, "Elektronik").await.to_string();
    let mut c = TestClient::new(app.clone());
    c.must_login("admin@example.com", "password").await;

    let first = c
        .submit_form(
            "/equipment",
            "/equipment/create",
            &[
                ("code", "ELK-100"),
                ("name", "Laptop Uji"),
                ("category_id", &cat_id),
                ("status", STATUS_AKTIF),
            ],
        )
        .await;
    assert_eq!(first.status, StatusCode::FOUND);
    assert_eq!(first.location.as_deref(), Some("/equipment"));
    assert_eq!(count_equipment(&app, "ELK-100").await, 1);

    let second = c
        .submit_form(
            "/equipment",
            "/equipment/create",
            &[
                ("code", "ELK-100"),
                ("name", "Laptop Uji"),
                ("category_id", &cat_id),
                ("status", STATUS_AKTIF),
            ],
        )
        .await;
    assert_eq!(second.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        second
            .body
            .contains("Kode peralatan sudah digunakan, gunakan kode lain.")
    );
    assert!(second.body.contains("value=\"ELK-100\""));
    assert_eq!(count_equipment(&app, "ELK-100").await, 1);
}

// ---- Tes wajib 3: update tanpa mengganti kode berhasil ----

#[tokio::test]
async fn test_perubahan_tanpa_mengganti_kode_berhasil_disimpan() {
    let app = test_app().await;
    let cat_id = category_id(&app, "Elektronik").await.to_string();
    let mut c = TestClient::new(app.clone());
    c.must_login("admin@example.com", "password").await;

    let created = c
        .submit_form(
            "/equipment",
            "/equipment/create",
            &[
                ("code", "ELK-100"),
                ("name", "Nama Lama"),
                ("category_id", &cat_id),
                ("status", STATUS_AKTIF),
            ],
        )
        .await;
    assert_eq!(created.status, StatusCode::FOUND);
    let eq = equipment_by_code(&app, "ELK-100")
        .await
        .expect("data uji dibuat");

    let resp = c
        .submit_form(
            &format!("/equipment/{}", eq.id),
            "/equipment",
            &[
                ("_method", "PUT"),
                ("code", "ELK-100"),
                ("name", "Nama Baru"),
                ("category_id", &cat_id),
                ("status", STATUS_NONAKTIF),
            ],
        )
        .await;
    assert_eq!(resp.status, StatusCode::FOUND);
    assert_eq!(resp.location.as_deref(), Some("/equipment"));

    let updated = equipment_by_code(&app, "ELK-100").await.expect("masih ada");
    assert_eq!(updated.id, eq.id);
    assert_eq!(updated.name, "Nama Baru");
    assert_eq!(updated.status, STATUS_NONAKTIF);

    // Pesan sukses tampil sekali pada halaman berikutnya.
    let index = c.get("/equipment").await;
    assert_eq!(index.status, StatusCode::OK);
    assert!(index.body.contains("Peralatan berhasil diperbarui."));
    let again = c.get("/equipment").await;
    assert!(!again.body.contains("Peralatan berhasil diperbarui."));
}

#[tokio::test]
async fn test_admin_dapat_menambah_dan_menghapus_peralatan() {
    let app = test_app().await;
    let cat_id = category_id(&app, "Furnitur").await.to_string();
    let mut c = TestClient::new(app.clone());
    c.must_login("admin@example.com", "password").await;

    let created = c
        .submit_form(
            "/equipment",
            "/equipment/create",
            &[
                ("code", "FRN-100"),
                ("name", "Rak Buku"),
                ("category_id", &cat_id),
                ("status", STATUS_AKTIF),
            ],
        )
        .await;
    assert_eq!(created.status, StatusCode::FOUND);
    let eq = equipment_by_code(&app, "FRN-100")
        .await
        .expect("data baru ada");

    let index = c.get("/equipment").await;
    assert!(index.body.contains("Peralatan berhasil ditambahkan."));

    let deleted = c
        .submit_form(
            &format!("/equipment/{}", eq.id),
            "/equipment",
            &[("_method", "DELETE")],
        )
        .await;
    assert_eq!(deleted.status, StatusCode::FOUND);
    assert_eq!(deleted.location.as_deref(), Some("/equipment"));
    assert_eq!(count_equipment(&app, "FRN-100").await, 0);
}

#[tokio::test]
async fn test_validasi_menolak_input_kosong() {
    let app = test_app().await;
    let mut c = TestClient::new(app);
    c.must_login("admin@example.com", "password").await;

    let resp = c
        .submit_form(
            "/equipment",
            "/equipment/create",
            &[
                ("code", ""),
                ("name", ""),
                ("category_id", ""),
                ("status", ""),
            ],
        )
        .await;
    assert_eq!(resp.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(resp.body.contains("Kode peralatan wajib diisi."));
    assert!(resp.body.contains("Nama peralatan wajib diisi."));
    assert!(resp.body.contains("Kategori wajib dipilih."));
    assert!(resp.body.contains("Status wajib dipilih."));
}

#[tokio::test]
async fn test_update_ke_kode_milik_peralatan_lain_ditolak() {
    let app = test_app().await;
    let cat_id = category_id(&app, "Elektronik").await.to_string();
    let first = equipment_by_code(&app, "ELK-001")
        .await
        .expect("ELK-001 ada");
    let second = equipment_by_code(&app, "ELK-002")
        .await
        .expect("ELK-002 ada");
    let mut c = TestClient::new(app.clone());
    c.must_login("admin@example.com", "password").await;

    let resp = c
        .submit_form(
            &format!("/equipment/{}", second.id),
            "/equipment",
            &[
                ("_method", "PUT"),
                ("code", &first.code),
                ("name", "Monitor Diubah"),
                ("category_id", &cat_id),
                ("status", STATUS_AKTIF),
            ],
        )
        .await;
    assert_eq!(resp.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        resp.body
            .contains("Kode peralatan sudah digunakan, gunakan kode lain.")
    );
    assert!(equipment_by_code(&app, "ELK-002").await.is_some());
}

#[tokio::test]
async fn test_update_dengan_kategori_tidak_valid_ditolak() {
    let app = test_app().await;
    let eq = equipment_by_code(&app, "ELK-001")
        .await
        .expect("ELK-001 ada");
    let mut c = TestClient::new(app);
    c.must_login("admin@example.com", "password").await;

    let resp = c
        .submit_form(
            &format!("/equipment/{}", eq.id),
            "/equipment",
            &[
                ("_method", "PUT"),
                ("code", &eq.code),
                ("name", &eq.name),
                ("category_id", "9999"),
                ("status", STATUS_AKTIF),
            ],
        )
        .await;
    assert_eq!(resp.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(resp.body.contains("Kategori yang dipilih tidak valid."));
}

#[tokio::test]
async fn test_admin_tanpa_token_csrf_ditolak() {
    let app = test_app().await;
    let cat_id = category_id(&app, "Elektronik").await.to_string();
    let mut c = TestClient::new(app.clone());
    c.must_login("admin@example.com", "password").await;

    let resp = c
        .post(
            "/equipment",
            &[
                ("code", "ELK-777"),
                ("name", "Tanpa Token"),
                ("category_id", &cat_id),
                ("status", STATUS_AKTIF),
            ],
        )
        .await;
    assert_eq!(resp.status.as_u16(), 419);
    assert_eq!(count_equipment(&app, "ELK-777").await, 0);
}

// ---- REST API ----

#[tokio::test]
async fn test_api_menolak_pengguna_belum_login_dengan_401() {
    let app = test_app().await;
    let mut c = TestClient::new(app);

    let resp = c.send(Method::GET, "/api/equipment", None).await;
    assert_eq!(resp.status, StatusCode::UNAUTHORIZED);
    let payload = parse_json(&resp.body);
    assert_eq!(payload["message"], "Unauthenticated.");
}

#[tokio::test]
async fn test_api_mengembalikan_json_untuk_pengguna_login() {
    let app = test_app().await;
    let mut c = TestClient::new(app);
    c.must_login("viewer@example.com", "password").await;

    let resp = c.get("/api/equipment").await;
    assert_eq!(resp.status, StatusCode::OK);
    let payload = parse_json(&resp.body);

    let data = payload["data"].as_array().expect("data array");
    assert_eq!(data.len(), 8);

    // Data diurutkan berdasarkan kode (ASC): ATK-001, DPK-001, DPK-002, ELK-001, ...
    assert_eq!(data[0]["code"], "ATK-001");
    let elk = &data[3];
    assert_eq!(elk["code"], "ELK-001");
    assert_eq!(elk["name"], "Laptop Lenovo ThinkPad");
    assert_eq!(elk["category"], "Elektronik");
    assert_eq!(elk["category_id"], 1);
    assert_eq!(elk["status"], "aktif");

    assert_eq!(payload["meta"]["total"], 8);
    assert_eq!(payload["meta"]["current_page"], 1);
    assert_eq!(payload["meta"]["last_page"], 1);
    assert_eq!(payload["meta"]["per_page"], 8);
    assert_eq!(payload["meta"]["from"], 1);
    assert_eq!(payload["meta"]["to"], 8);
    assert_eq!(payload["summary"]["total"], 8);
    assert_eq!(payload["summary"]["aktif"], 6);
    assert_eq!(payload["summary"]["nonaktif"], 2);
}

#[tokio::test]
async fn test_api_dapat_mencari_berdasarkan_kode_atau_nama() {
    let app = test_app().await;
    let mut c = TestClient::new(app);
    c.must_login("viewer@example.com", "password").await;

    let cases = [
        ("search=laptop", 1usize, 1i64),
        ("search=ELK", 3, 3),
        ("search=tidak-ada", 0, 0),
    ];
    for (query, want_count, want_total) in cases {
        let resp = c.get(&format!("/api/equipment?{query}")).await;
        assert_eq!(resp.status, StatusCode::OK, "{query}");
        let payload = parse_json(&resp.body);
        let data = payload["data"].as_array().unwrap();
        assert_eq!(data.len(), want_count, "{query}");
        assert_eq!(payload["meta"]["total"], want_total, "{query}");
        assert_eq!(payload["summary"]["total"], want_total, "{query}");
        if want_count == 0 {
            assert!(
                resp.body.contains("\"data\":[]"),
                "{query}: {body}",
                body = resp.body
            );
        }
    }

    let laptop = c.get("/api/equipment?search=laptop").await;
    let payload = parse_json(&laptop.body);
    assert_eq!(payload["data"][0]["code"], "ELK-001");
}

#[tokio::test]
async fn test_api_dapat_memfilter_kategori_dan_status() {
    let app = test_app().await;
    let elektronik = category_id(&app, "Elektronik").await;
    let mut c = TestClient::new(app);
    c.must_login("viewer@example.com", "password").await;

    let resp = c
        .get(&format!("/api/equipment?category_id={elektronik}"))
        .await;
    assert_eq!(resp.status, StatusCode::OK);
    let payload = parse_json(&resp.body);
    assert_eq!(payload["data"].as_array().unwrap().len(), 3);
    assert_eq!(payload["summary"]["total"], 3);
    assert_eq!(payload["summary"]["aktif"], 2);
    assert_eq!(payload["summary"]["nonaktif"], 1);

    let resp = c.get("/api/equipment?status=nonaktif").await;
    assert_eq!(resp.status, StatusCode::OK);
    let payload = parse_json(&resp.body);
    assert_eq!(payload["data"].as_array().unwrap().len(), 2);
    assert_eq!(payload["summary"]["nonaktif"], 2);
    assert_eq!(payload["summary"]["aktif"], 0);

    // Kombinasi kategori + status + pencarian.
    let resp = c
        .get(&format!(
            "/api/equipment?category_id={elektronik}&status=aktif&search=ELK"
        ))
        .await;
    assert_eq!(resp.status, StatusCode::OK);
    let payload = parse_json(&resp.body);
    let data = payload["data"].as_array().unwrap();
    assert_eq!(data.len(), 2);
    assert_eq!(payload["summary"]["total"], 2);
    assert_eq!(payload["summary"]["aktif"], 2);
    for item in data {
        assert_eq!(item["category_id"], elektronik);
        assert_eq!(item["status"], STATUS_AKTIF);
        assert!(item["code"].as_str().unwrap().starts_with("ELK"));
    }
}

#[tokio::test]
async fn test_api_membagi_hasil_ke_dalam_halaman() {
    let app = test_app().await;

    // Kosongkan data seed lalu isi 10 peralatan berurutan.
    sqlx::query("DELETE FROM equipment")
        .execute(&app.db.pool)
        .await
        .unwrap();
    let cat_id = category_id(&app, "Elektronik").await;
    for i in 1..=10 {
        let code = format!("EQP-{i:03}");
        app.equipment_repo
            .create(&EquipmentInput {
                code,
                name: format!("Peralatan {i}"),
                category_id: cat_id,
                status: STATUS_AKTIF.to_string(),
            })
            .await
            .expect("buat equipment");
    }

    let mut c = TestClient::new(app);
    c.must_login("viewer@example.com", "password").await;

    let resp = c.get("/api/equipment").await;
    assert_eq!(resp.status, StatusCode::OK);
    let page1 = parse_json(&resp.body);
    assert_eq!(page1["data"].as_array().unwrap().len(), 8);
    assert_eq!(page1["meta"]["total"], 10);
    assert_eq!(page1["meta"]["per_page"], 8);
    assert_eq!(page1["meta"]["last_page"], 2);
    assert_eq!(page1["meta"]["from"], 1);
    assert_eq!(page1["meta"]["to"], 8);

    let resp = c.get("/api/equipment?page=2").await;
    assert_eq!(resp.status, StatusCode::OK);
    let page2 = parse_json(&resp.body);
    let data2 = page2["data"].as_array().unwrap();
    assert_eq!(data2.len(), 2);
    assert_eq!(page2["meta"]["current_page"], 2);
    assert_eq!(page2["meta"]["from"], 9);
    assert_eq!(page2["meta"]["to"], 10);
    assert_eq!(data2[0]["code"], "EQP-009");

    let resp = c.get("/api/equipment?per_page=3&page=2").await;
    assert_eq!(resp.status, StatusCode::OK);
    let custom = parse_json(&resp.body);
    let data = custom["data"].as_array().unwrap();
    assert_eq!(data.len(), 3);
    assert_eq!(custom["meta"]["last_page"], 4);
    assert_eq!(custom["meta"]["per_page"], 3);
    assert_eq!(data[0]["code"], "EQP-004");
}

#[tokio::test]
async fn test_api_menolak_parameter_filter_tidak_valid() {
    let app = test_app().await;
    let mut c = TestClient::new(app);
    c.must_login("viewer@example.com", "password").await;

    let cases = [
        ("status=rusak", "status"),
        ("category_id=999", "category_id"),
        ("category_id=abc", "category_id"),
        ("page=0", "page"),
        ("per_page=100", "per_page"),
        ("per_page=0", "per_page"),
    ];
    for (query, field) in cases {
        let resp = c.get(&format!("/api/equipment?{query}")).await;
        assert_eq!(
            resp.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{query}: {}",
            resp.body
        );
        let payload = parse_json(&resp.body);
        let errors = payload["errors"].as_object().expect("errors object");
        assert!(
            errors
                .get(field)
                .and_then(|v| v.as_array())
                .map(|a| !a.is_empty())
                .unwrap_or(false),
            "{query}: errors.{field} tidak ada; body: {}",
            resp.body
        );
    }
}

#[tokio::test]
async fn test_api_halaman_di_luar_jangkauan_mengembalikan_data_kosong() {
    let app = test_app().await;
    let mut c = TestClient::new(app);
    c.must_login("viewer@example.com", "password").await;

    let resp = c.get("/api/equipment?page=99").await;
    assert_eq!(resp.status, StatusCode::OK);
    let payload = parse_json(&resp.body);
    assert_eq!(payload["data"].as_array().unwrap().len(), 0);
    assert_eq!(payload["meta"]["current_page"], 99);
    assert_eq!(payload["meta"]["total"], 8);
    assert!(payload["meta"]["from"].is_null());
    assert!(payload["meta"]["to"].is_null());
    assert!(resp.body.contains("\"data\":[]"));
}

// ---- Unit kecil: helper murni ----

#[test]
fn test_helper_peran_dan_status() {
    let admin = User {
        id: 1,
        name: "Admin".into(),
        email: "admin@example.com".into(),
        role: "admin".into(),
        password_hash: String::new(),
    };
    let viewer = User {
        role: "viewer".into(),
        ..admin.clone()
    };
    assert!(admin.is_admin());
    assert!(!viewer.is_admin());
    assert!(crate::domain::email::is_valid_email("admin@example.com"));
    assert!(!crate::domain::email::is_valid_email("bukan-email"));
    assert_eq!(crate::delivery::http::view::initial("admin"), "A");
    assert_eq!(crate::delivery::http::view::initial("  "), "?");
    let _ = ApiEquipment {
        id: 1,
        code: "X".into(),
        name: "X".into(),
        category: "X".into(),
        category_id: 1,
        status: "aktif".into(),
    };
    let _ = EquipmentFilter::default();
}

// ---- Logging terstruktur ----

#[tokio::test]
async fn test_log_akses_request_json_dengan_trace_id() {
    let app = test_app().await;
    let mut c = TestClient::new(app.clone());

    let resp = c
        .send_with_headers(
            Method::GET,
            "/login",
            None,
            &[(
                "traceparent",
                "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01",
            )],
        )
        .await;
    assert_eq!(resp.status, StatusCode::OK);
    assert_eq!(
        resp.request_id.as_deref(),
        Some("4bf92f3577b34da6a3ce929d0e0e4736"),
        "X-Request-ID harus memakai trace id dari traceparent"
    );

    let entries = app.logs.entries();
    let access = find_log(&entries, |e| {
        e["event_action"] == "http.request" && e["http_request_path"] == "/login"
    })
    .unwrap_or_else(|| panic!("baris log akses http.request untuk /login tidak ditemukan"));

    let checks = [
        ("severity", json!("INFO")),
        ("level", json!("info")),
        ("logger", json!("http")),
        ("message", json!("http request completed")),
        ("service", json!("katalog-peralatan")),
        ("service_version", json!(VERSION)),
        ("environment", json!("test")),
        ("trace_id", json!("4bf92f3577b34da6a3ce929d0e0e4736")),
        ("span_id", json!("00f067aa0ba902b7")),
        ("event_action", json!("http.request")),
        ("event_outcome", json!("success")),
        ("http_request_method", json!("GET")),
        ("http_request_path", json!("/login")),
        ("http_response_status", json!(200)),
    ];
    for (key, want) in checks {
        assert_eq!(access[key], want, "field {key} tidak sesuai");
    }
    for key in [
        "timestamp",
        "http_response_latency_ms",
        "http_response_bytes",
        "client_ip",
        "user_agent",
    ] {
        assert!(
            access.get(key).is_some(),
            "field {key} tidak ada pada log akses"
        );
    }
}

#[tokio::test]
async fn test_log_tidak_memuat_password_atau_token_sesi() {
    let app = test_app().await;
    let mut c = TestClient::new(app.clone());

    const SECRET: &str = "sangat-rahasia-123";
    let failed = c.login("admin@example.com", SECRET).await;
    assert_eq!(failed.status, StatusCode::UNPROCESSABLE_ENTITY);
    c.must_login("admin@example.com", "password").await;

    let raw = app.logs.string();
    assert!(
        !raw.contains(SECRET),
        "password yang dicoba saat login tidak boleh tercatat di log"
    );
    for value in c.cookies.values() {
        assert!(
            !value.is_empty() && !raw.contains(value),
            "nilai cookie sesi tidak boleh tercatat di log"
        );
    }

    let entries = app.logs.entries();
    for entry in &entries {
        for forbidden in ["password", "cookie", "csrf_token", "_token", "session_id"] {
            assert!(
                entry.get(forbidden).is_none(),
                "log tidak boleh memuat field {forbidden}"
            );
        }
    }

    let login_failed = find_log(&entries, |e| {
        e["event_action"] == "auth.login" && e["event_outcome"] == "failure"
    })
    .expect("log auth.login gagal tidak ditemukan");
    assert_eq!(login_failed["severity"], "WARNING");
    assert_eq!(login_failed["level"], "warn");
    assert_eq!(login_failed["reason"], "invalid_credentials");

    let login_ok = find_log(&entries, |e| {
        e["event_action"] == "auth.login" && e["event_outcome"] == "success"
    })
    .expect("log auth.login berhasil tidak ditemukan");
    assert_eq!(login_ok["severity"], "INFO");
    assert_eq!(login_ok["email"], "admin@example.com");
    assert_eq!(login_ok["user_role"], "admin");
    assert!(login_ok.get("user_id").is_some());
    assert!(
        login_ok["trace_id"]
            .as_str()
            .map(|s| !s.is_empty())
            .unwrap_or(false),
        "log login berhasil harus membawa trace_id request"
    );
}

#[tokio::test]
async fn test_log_keamanan_saat_viewer_ditolak() {
    let app = test_app().await;
    let mut c = TestClient::new(app.clone());
    c.must_login("viewer@example.com", "password").await;

    let resp = c.submit_form("/equipment", "/equipment", &[]).await;
    assert_eq!(resp.status, StatusCode::FORBIDDEN);

    let entries = app.logs.entries();
    let denied = find_log(&entries, |e| e["event_action"] == "security.access_denied")
        .expect("log security.access_denied tidak ditemukan");
    let checks = [
        ("severity", json!("WARNING")),
        ("level", json!("warn")),
        ("logger", json!("security")),
        ("event_outcome", json!("denied")),
        ("reason", json!("admin_role_required")),
        ("user_role", json!("viewer")),
        ("http_request_method", json!("POST")),
        ("http_request_path", json!("/equipment")),
    ];
    for (key, want) in checks {
        assert_eq!(denied[key], want, "field {key} tidak sesuai");
    }
    assert!(
        denied.get("user_id").is_some(),
        "log access_denied harus memuat user_id"
    );

    let access = find_log(&entries, |e| {
        e["event_action"] == "http.request"
            && e["http_request_path"] == "/equipment"
            && e["http_response_status"] == json!(403)
    })
    .expect("log akses 403 untuk /equipment tidak ditemukan");
    assert_eq!(access["severity"], "WARNING");
    assert_eq!(access["event_outcome"], "failure");
    assert_eq!(access["user_role"], "viewer");
}

#[tokio::test]
async fn test_log_permintaan_api_tanpa_login() {
    let app = test_app().await;
    let mut c = TestClient::new(app.clone());

    let resp = c
        .send_with_headers(
            Method::GET,
            "/api/equipment",
            None,
            &[
                ("Accept", "application/json"),
                (
                    "X-Cloud-Trace-Context",
                    "105445aa7843bc8bf206b120001000/1;o=1",
                ),
            ],
        )
        .await;
    assert_eq!(resp.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        resp.request_id.as_deref(),
        Some("105445aa7843bc8bf206b120001000"),
        "X-Request-ID harus memakai trace id dari X-Cloud-Trace-Context"
    );

    let entries = app.logs.entries();
    let denied = find_log(&entries, |e| {
        e["event_action"] == "security.unauthenticated"
    })
    .expect("log security.unauthenticated tidak ditemukan");
    let checks = [
        ("severity", json!("WARNING")),
        ("event_outcome", json!("denied")),
        ("reason", json!("unauthenticated")),
        ("trace_id", json!("105445aa7843bc8bf206b120001000")),
        ("span_id", json!("0000000000000001")),
    ];
    for (key, want) in checks {
        assert_eq!(denied[key], want, "field {key} tidak sesuai");
    }

    let access = find_log(&entries, |e| {
        e["event_action"] == "http.request" && e["http_request_path"] == "/api/equipment"
    })
    .expect("log akses 401 tidak ditemukan");
    assert_eq!(access["http_response_status"], json!(401));
    assert_eq!(access["severity"], "WARNING");
}
