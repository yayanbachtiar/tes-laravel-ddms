use std::collections::HashMap;

use chrono::Utc;
use sqlx::any::{AnyPoolOptions, AnyRow};
use sqlx::{Any, AnyPool, Row};

use crate::config::Config;
use crate::models::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DbKind {
    MySql,
    Sqlite,
}

/// Db membungkus pool koneksi (driver `sqlx::Any`, sehingga satu jalur kode
/// dipakai untuk MySQL maupun SQLite) beserta seluruh query aplikasi.
#[derive(Clone)]
pub struct Db {
    pub pool: AnyPool,
    pub kind: DbKind,
}

const SCHEMA_MYSQL: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS users (
        id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
        name VARCHAR(255) NOT NULL,
        email VARCHAR(255) NOT NULL,
        role VARCHAR(16) NOT NULL DEFAULT 'viewer',
        password VARCHAR(255) NOT NULL,
        created_at VARCHAR(19) NULL,
        updated_at VARCHAR(19) NULL,
        UNIQUE KEY users_email_unique (email)
    ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci",
    "CREATE TABLE IF NOT EXISTS categories (
        id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
        name VARCHAR(255) NOT NULL,
        created_at VARCHAR(19) NULL,
        updated_at VARCHAR(19) NULL,
        UNIQUE KEY categories_name_unique (name)
    ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci",
    "CREATE TABLE IF NOT EXISTS equipment (
        id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
        code VARCHAR(255) NOT NULL,
        name VARCHAR(255) NOT NULL,
        category_id BIGINT UNSIGNED NOT NULL,
        status VARCHAR(16) NOT NULL DEFAULT 'aktif',
        created_at VARCHAR(19) NULL,
        updated_at VARCHAR(19) NULL,
        UNIQUE KEY equipment_code_unique (code),
        KEY equipment_category_id_index (category_id),
        CONSTRAINT equipment_category_id_foreign FOREIGN KEY (category_id) REFERENCES categories (id) ON DELETE CASCADE
    ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci",
    "CREATE TABLE IF NOT EXISTS sessions (
        id VARCHAR(64) NOT NULL PRIMARY KEY,
        user_id BIGINT UNSIGNED NULL,
        csrf_token VARCHAR(64) NOT NULL,
        flash_success VARCHAR(255) NULL,
        intended_url VARCHAR(255) NULL,
        created_at VARCHAR(19) NULL,
        expires_at VARCHAR(19) NOT NULL,
        KEY sessions_user_id_index (user_id),
        KEY sessions_expires_at_index (expires_at)
    ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci",
];

const SCHEMA_SQLITE: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS users (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        name TEXT NOT NULL,
        email TEXT NOT NULL UNIQUE,
        role TEXT NOT NULL DEFAULT 'viewer',
        password TEXT NOT NULL,
        created_at TEXT NULL,
        updated_at TEXT NULL
    )",
    "CREATE TABLE IF NOT EXISTS categories (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        name TEXT NOT NULL UNIQUE,
        created_at TEXT NULL,
        updated_at TEXT NULL
    )",
    "CREATE TABLE IF NOT EXISTS equipment (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        code TEXT NOT NULL UNIQUE,
        name TEXT NOT NULL,
        category_id INTEGER NOT NULL REFERENCES categories (id) ON DELETE CASCADE,
        status TEXT NOT NULL DEFAULT 'aktif',
        created_at TEXT NULL,
        updated_at TEXT NULL
    )",
    "CREATE INDEX IF NOT EXISTS equipment_category_id_index ON equipment (category_id)",
    "CREATE TABLE IF NOT EXISTS sessions (
        id TEXT NOT NULL PRIMARY KEY,
        user_id INTEGER NULL,
        csrf_token TEXT NOT NULL,
        flash_success TEXT NULL,
        intended_url TEXT NULL,
        created_at TEXT NULL,
        expires_at TEXT NOT NULL
    )",
    "CREATE INDEX IF NOT EXISTS sessions_user_id_index ON sessions (user_id)",
    "CREATE INDEX IF NOT EXISTS sessions_expires_at_index ON sessions (expires_at)",
];

const SEED_CATEGORIES: &[&str] = &[
    "Elektronik",
    "Furnitur",
    "Alat Tulis",
    "Peralatan Dapur Kantor",
];

const SEED_USERS: &[(&str, &str, &str)] = &[
    ("Admin", "admin@example.com", ROLE_ADMIN),
    ("Viewer", "viewer@example.com", ROLE_VIEWER),
];

const SEED_EQUIPMENT: &[(&str, &str, &str, &str)] = &[
    (
        "ELK-001",
        "Laptop Lenovo ThinkPad",
        "Elektronik",
        STATUS_AKTIF,
    ),
    ("ELK-002", "Monitor 24 inci", "Elektronik", STATUS_AKTIF),
    ("ELK-003", "Printer Laser", "Elektronik", STATUS_NONAKTIF),
    ("FRN-001", "Meja Kerja", "Furnitur", STATUS_AKTIF),
    ("FRN-002", "Kursi Ergonomis", "Furnitur", STATUS_AKTIF),
    ("ATK-001", "Paket Alat Tulis", "Alat Tulis", STATUS_AKTIF),
    (
        "DPK-001",
        "Dispenser Air",
        "Peralatan Dapur Kantor",
        STATUS_AKTIF,
    ),
    (
        "DPK-002",
        "Mesin Kopi",
        "Peralatan Dapur Kantor",
        STATUS_NONAKTIF,
    ),
];

pub fn now_string() -> String {
    Utc::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

impl Db {
    /// Membuka koneksi database sesuai konfigurasi.
    pub async fn connect(cfg: &Config) -> Result<Db, String> {
        sqlx::any::install_default_drivers();

        let driver = cfg.db_driver.to_lowercase();
        let (url, kind) = match driver.as_str() {
            "sqlite" | "sqlite3" => (
                format!("sqlite://{}?mode=rwc", cfg.db_database),
                DbKind::Sqlite,
            ),
            "mysql" | "mariadb" => (
                format!(
                    "mysql://{}:{}@{}:{}/{}",
                    urlencoding::encode(&cfg.db_username),
                    urlencoding::encode(&cfg.db_password),
                    cfg.db_host,
                    cfg.db_port,
                    cfg.db_database
                ),
                DbKind::MySql,
            ),
            other => {
                return Err(format!(
                    "DB_CONNECTION tidak dikenal: {other:?} (gunakan mysql atau sqlite)"
                ));
            }
        };

        // SQLite hanya mengizinkan satu penulis; satu koneksi menghindari
        // error "database is locked" pada beban bersamaan.
        let max_conns = if kind == DbKind::Sqlite { 1 } else { 10 };
        let pool = AnyPoolOptions::new()
            .max_connections(max_conns)
            .connect(&url)
            .await
            .map_err(|e| format!("gagal terhubung ke database: {e}"))?;

        Ok(Db { pool, kind })
    }

    /// Membuat seluruh tabel yang dibutuhkan bila belum ada.
    pub async fn migrate(&self) -> Result<(), sqlx::Error> {
        let statements = match self.kind {
            DbKind::MySql => SCHEMA_MYSQL,
            DbKind::Sqlite => SCHEMA_SQLITE,
        };
        for stmt in statements {
            sqlx::query(stmt).execute(&self.pool).await?;
        }
        Ok(())
    }

    /// Menghapus seluruh tabel aplikasi (dipakai oleh flag -fresh).
    pub async fn drop_all(&self) -> Result<(), sqlx::Error> {
        for table in ["sessions", "equipment", "categories", "users"] {
            sqlx::query(&format!("DROP TABLE IF EXISTS {table}"))
                .execute(&self.pool)
                .await?;
        }
        Ok(())
    }

    /// Mengisi data awal: 4 kategori, 2 akun uji, dan 8 peralatan contoh.
    /// Bersifat idempoten (update-or-create) sehingga aman dijalankan ulang.
    pub async fn seed(&self, bcrypt_cost: u32) -> Result<(), sqlx::Error> {
        let mut tx = self.pool.begin().await?;
        let now = now_string();

        let mut category_ids: HashMap<String, i64> = HashMap::new();
        for name in SEED_CATEGORIES {
            let existing: Option<AnyRow> = sqlx::query("SELECT id FROM categories WHERE name = ?")
                .bind(*name)
                .fetch_optional(&mut *tx)
                .await?;
            let id = match existing {
                Some(row) => row.try_get::<i64, _>("id")?,
                None => {
                    sqlx::query(
                        "INSERT INTO categories (name, created_at, updated_at) VALUES (?, ?, ?)",
                    )
                    .bind(*name)
                    .bind(&now)
                    .bind(&now)
                    .execute(&mut *tx)
                    .await?;
                    // Ambil ulang lewat SELECT agar id benar di MySQL maupun SQLite.
                    let inserted: AnyRow = sqlx::query("SELECT id FROM categories WHERE name = ?")
                        .bind(*name)
                        .fetch_one(&mut *tx)
                        .await?;
                    inserted.try_get::<i64, _>("id")?
                }
            };
            category_ids.insert((*name).to_string(), id);
        }

        for (name, email, role) in SEED_USERS {
            let hash = crate::auth::hash_password("password", bcrypt_cost)
                .map_err(|e| sqlx::Error::Protocol(format!("bcrypt: {e}")))?;
            let existing: Option<AnyRow> =
                sqlx::query("SELECT id FROM users WHERE lower(email) = lower(?)")
                    .bind(*email)
                    .fetch_optional(&mut *tx)
                    .await?;
            match existing {
                Some(row) => {
                    let id: i64 = row.try_get("id")?;
                    sqlx::query(
                        "UPDATE users SET name = ?, role = ?, password = ?, updated_at = ? WHERE id = ?",
                    )
                    .bind(*name)
                    .bind(*role)
                    .bind(&hash)
                    .bind(&now)
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
                }
                None => {
                    sqlx::query(
                        "INSERT INTO users (name, email, role, password, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?)",
                    )
                    .bind(*name)
                    .bind(*email)
                    .bind(*role)
                    .bind(&hash)
                    .bind(&now)
                    .bind(&now)
                    .execute(&mut *tx)
                    .await?;
                }
            }
        }

        for (code, name, category, status) in SEED_EQUIPMENT {
            let category_id = *category_ids.get(*category).ok_or_else(|| {
                sqlx::Error::Protocol(format!("kategori seed tidak ditemukan: {category}"))
            })?;
            let existing: Option<AnyRow> = sqlx::query("SELECT id FROM equipment WHERE code = ?")
                .bind(*code)
                .fetch_optional(&mut *tx)
                .await?;
            match existing {
                Some(row) => {
                    let id: i64 = row.try_get("id")?;
                    sqlx::query(
                        "UPDATE equipment SET name = ?, category_id = ?, status = ?, updated_at = ? WHERE id = ?",
                    )
                    .bind(*name)
                    .bind(category_id)
                    .bind(*status)
                    .bind(&now)
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
                }
                None => {
                    sqlx::query(
                        "INSERT INTO equipment (code, name, category_id, status, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?)",
                    )
                    .bind(*code)
                    .bind(*name)
                    .bind(category_id)
                    .bind(*status)
                    .bind(&now)
                    .bind(&now)
                    .execute(&mut *tx)
                    .await?;
                }
            }
        }

        tx.commit().await?;
        Ok(())
    }

    pub async fn count_users(&self) -> Result<i64, sqlx::Error> {
        let row = sqlx::query("SELECT COUNT(*) AS n FROM users")
            .fetch_one(&self.pool)
            .await?;
        row.try_get::<i64, _>("n")
    }

    // ---- Users ----

    pub async fn user_by_email(&self, email: &str) -> Result<Option<User>, sqlx::Error> {
        sqlx::query_as::<Any, User>(
            "SELECT id, name, email, role, password FROM users WHERE lower(email) = lower(?) LIMIT 1",
        )
        .bind(email)
        .fetch_optional(&self.pool)
        .await
    }

    // ---- Categories ----

    pub async fn categories(&self) -> Result<Vec<Category>, sqlx::Error> {
        sqlx::query_as::<Any, Category>("SELECT id, name FROM categories ORDER BY name ASC")
            .fetch_all(&self.pool)
            .await
    }

    pub async fn category_exists(&self, id: i64) -> Result<bool, sqlx::Error> {
        let row = sqlx::query("SELECT COUNT(*) AS n FROM categories WHERE id = ?")
            .bind(id)
            .fetch_one(&self.pool)
            .await?;
        Ok(row.try_get::<i64, _>("n")? > 0)
    }

    // ---- Equipment ----

    pub async fn equipment_by_id(&self, id: i64) -> Result<Option<Equipment>, sqlx::Error> {
        sqlx::query_as::<Any, Equipment>(
            "SELECT e.id, e.code, e.name, e.category_id, COALESCE(c.name, '') AS category_name, e.status
             FROM equipment e LEFT JOIN categories c ON c.id = e.category_id
             WHERE e.id = ?",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
    }

    /// Memeriksa apakah kode sudah dipakai peralatan lain. `exclude_id` adalah
    /// id peralatan yang sedang diubah (None saat membuat data baru).
    pub async fn equipment_code_exists(
        &self,
        code: &str,
        exclude_id: Option<i64>,
    ) -> Result<bool, sqlx::Error> {
        let row = sqlx::query("SELECT COUNT(*) AS n FROM equipment WHERE code = ? AND id <> ?")
            .bind(code)
            .bind(exclude_id.unwrap_or(0))
            .fetch_one(&self.pool)
            .await?;
        Ok(row.try_get::<i64, _>("n")? > 0)
    }

    pub async fn create_equipment(&self, input: &EquipmentInput) -> Result<i64, sqlx::Error> {
        let now = now_string();
        let result = sqlx::query(
            "INSERT INTO equipment (code, name, category_id, status, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(&input.code)
        .bind(&input.name)
        .bind(input.category_id)
        .bind(&input.status)
        .bind(&now)
        .bind(&now)
        .execute(&self.pool)
        .await?;

        if let Some(id) = result.last_insert_id() {
            if id > 0 {
                return Ok(id);
            }
        }
        // Sebagian backend (SQLite via Any) tidak mengisi last_insert_id;
        // ambil ulang berdasarkan kode yang unik.
        let row: AnyRow = sqlx::query("SELECT id FROM equipment WHERE code = ?")
            .bind(&input.code)
            .fetch_one(&self.pool)
            .await?;
        row.try_get("id")
    }

    pub async fn update_equipment(
        &self,
        id: i64,
        input: &EquipmentInput,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE equipment SET code = ?, name = ?, category_id = ?, status = ?, updated_at = ? WHERE id = ?",
        )
        .bind(&input.code)
        .bind(&input.name)
        .bind(input.category_id)
        .bind(&input.status)
        .bind(now_string())
        .bind(id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn delete_equipment(&self, id: i64) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM equipment WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Query daftar peralatan lengkap dengan filter, ringkasan (sebelum
    /// pagination), dan metadata pagination.
    pub async fn list_equipment(
        &self,
        filter: &EquipmentFilter,
    ) -> Result<(Vec<ApiEquipment>, PaginationMeta, Summary), sqlx::Error> {
        enum Bind {
            Text(String),
            Int(i64),
        }

        let mut where_parts: Vec<String> = Vec::new();
        let mut binds: Vec<Bind> = Vec::new();

        if !filter.search.is_empty() {
            where_parts.push("(e.code LIKE ? OR e.name LIKE ?)".to_string());
            let pattern = format!("%{}%", filter.search);
            binds.push(Bind::Text(pattern.clone()));
            binds.push(Bind::Text(pattern));
        }
        if let Some(category_id) = filter.category_id {
            where_parts.push("e.category_id = ?".to_string());
            binds.push(Bind::Int(category_id));
        }
        if !filter.status.is_empty() {
            where_parts.push("e.status = ?".to_string());
            binds.push(Bind::Text(filter.status.clone()));
        }

        let where_sql = if where_parts.is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", where_parts.join(" AND "))
        };

        // COUNT(CASE WHEN ...) dipakai agar hasilnya bilangan bulat di MySQL
        // maupun SQLite (SUM di MySQL menghasilkan DECIMAL).
        let summary_sql = format!(
            "SELECT COUNT(*) AS total,
                    COUNT(CASE WHEN e.status = 'aktif' THEN 1 END) AS aktif,
                    COUNT(CASE WHEN e.status = 'nonaktif' THEN 1 END) AS nonaktif
             FROM equipment e{where_sql}"
        );
        let mut summary_query = sqlx::query(&summary_sql);
        for bind in &binds {
            summary_query = match bind {
                Bind::Text(s) => summary_query.bind(s.clone()),
                Bind::Int(i) => summary_query.bind(*i),
            };
        }
        let row = summary_query.fetch_one(&self.pool).await?;
        let summary = Summary {
            total: row.try_get::<i64, _>("total")?,
            aktif: row.try_get::<i64, _>("aktif")?,
            nonaktif: row.try_get::<i64, _>("nonaktif")?,
        };

        let last_page = if summary.total > 0 {
            (summary.total + filter.per_page - 1) / filter.per_page
        } else {
            1
        };
        let mut meta = PaginationMeta {
            current_page: filter.page,
            last_page,
            per_page: filter.per_page,
            total: summary.total,
            from: None,
            to: None,
        };

        let mut items: Vec<ApiEquipment> = Vec::new();
        let offset = (filter.page - 1) * filter.per_page;
        if offset < summary.total {
            let list_sql = format!(
                "SELECT e.id, e.code, e.name, COALESCE(c.name, '') AS category, e.category_id, e.status
                 FROM equipment e LEFT JOIN categories c ON c.id = e.category_id{where_sql}
                 ORDER BY e.code ASC, e.id ASC LIMIT ? OFFSET ?"
            );
            let mut list_query = sqlx::query_as::<Any, ApiEquipment>(&list_sql);
            for bind in &binds {
                list_query = match bind {
                    Bind::Text(s) => list_query.bind(s.clone()),
                    Bind::Int(i) => list_query.bind(*i),
                };
            }
            items = list_query
                .bind(filter.per_page)
                .bind(offset)
                .fetch_all(&self.pool)
                .await?;

            if !items.is_empty() {
                meta.from = Some(offset + 1);
                meta.to = Some(offset + items.len() as i64);
            }
        }

        Ok((items, meta, summary))
    }

    // ---- Sessions ----

    pub async fn create_session(&self, sess: &Session) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO sessions (id, user_id, csrf_token, flash_success, intended_url, created_at, expires_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&sess.id)
        .bind(sess.user_id)
        .bind(&sess.csrf_token)
        .bind(&sess.flash_success)
        .bind(&sess.intended_url)
        .bind(now_string())
        .bind(&sess.expires_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Mengambil sesi yang belum kedaluwarsa beserta penggunanya (bila sesi
    /// milik pengguna yang sudah login).
    pub async fn session_with_user(
        &self,
        id: &str,
    ) -> Result<Option<(Session, Option<User>)>, sqlx::Error> {
        let row: Option<AnyRow> = sqlx::query(
            "SELECT s.id AS s_id, s.user_id AS s_user_id, s.csrf_token AS s_csrf,
                    s.flash_success AS s_flash, s.intended_url AS s_intended, s.expires_at AS s_expires,
                    u.id AS u_id, u.name AS u_name, u.email AS u_email, u.role AS u_role, u.password AS u_password
             FROM sessions s LEFT JOIN users u ON u.id = s.user_id
             WHERE s.id = ? AND s.expires_at > ?",
        )
        .bind(id)
        .bind(now_string())
        .fetch_optional(&self.pool)
        .await?;

        let Some(row) = row else {
            return Ok(None);
        };

        let sess = Session {
            id: row.try_get("s_id")?,
            user_id: row.try_get("s_user_id")?,
            csrf_token: row.try_get("s_csrf")?,
            flash_success: row.try_get("s_flash")?,
            intended_url: row.try_get("s_intended")?,
            expires_at: row.try_get("s_expires")?,
        };

        let user = match row.try_get::<Option<i64>, _>("u_id")? {
            Some(uid) => Some(User {
                id: uid,
                name: row.try_get("u_name")?,
                email: row.try_get("u_email")?,
                role: row.try_get("u_role")?,
                password: row.try_get("u_password")?,
            }),
            None => None,
        };

        Ok(Some((sess, user)))
    }

    pub async fn delete_session(&self, id: &str) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM sessions WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn set_flash(&self, id: &str, message: &str) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE sessions SET flash_success = ? WHERE id = ?")
            .bind(message)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Membaca pesan flash lalu menghapusnya agar hanya tampil sekali.
    pub async fn take_flash(&self, id: &str) -> Result<Option<String>, sqlx::Error> {
        let row: Option<AnyRow> = sqlx::query("SELECT flash_success FROM sessions WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        let Some(row) = row else { return Ok(None) };
        let message: Option<String> = row.try_get("flash_success")?;
        match message {
            Some(msg) if !msg.is_empty() => {
                sqlx::query("UPDATE sessions SET flash_success = NULL WHERE id = ?")
                    .bind(id)
                    .execute(&self.pool)
                    .await?;
                Ok(Some(msg))
            }
            _ => Ok(None),
        }
    }

    pub async fn set_intended(&self, id: &str, url: &str) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE sessions SET intended_url = ? WHERE id = ?")
            .bind(url)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn take_intended(&self, id: &str) -> Result<Option<String>, sqlx::Error> {
        let row: Option<AnyRow> = sqlx::query("SELECT intended_url FROM sessions WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        let Some(row) = row else { return Ok(None) };
        let url: Option<String> = row.try_get("intended_url")?;
        Ok(url.filter(|u| !u.is_empty()))
    }
}
