use chrono::Utc;
use sqlx::any::{AnyPoolOptions, AnyRow};
use sqlx::{AnyPool, Row};

use crate::config::Config;
use crate::domain::errors::RepositoryError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DbKind {
    MySql,
    Sqlite,
}

/// Db membungkus pool koneksi database beserta dialeknya.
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

/// Mengubah error sqlx menjadi error domain [`RepositoryError`].
pub fn repo_err(err: sqlx::Error) -> RepositoryError {
    RepositoryError(err.to_string())
}

pub fn now_string() -> String {
    Utc::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

/// Nilai bind sederhana agar query dinamis (filter daftar peralatan) mudah
/// dibangun tanpa bergantung pada tipe konkret driver.
#[derive(Debug, Clone)]
pub enum BindValue {
    Text(String),
    Int(i64),
}

fn apply_binds<'q>(
    mut query: sqlx::query::Query<'q, sqlx::Any, sqlx::any::AnyArguments<'q>>,
    binds: &[BindValue],
) -> sqlx::query::Query<'q, sqlx::Any, sqlx::any::AnyArguments<'q>> {
    for value in binds {
        query = match value {
            BindValue::Text(s) => query.bind(s.clone()),
            BindValue::Int(i) => query.bind(*i),
        };
    }
    query
}

impl Db {
    /// Membuka koneksi database sesuai konfigurasi.
    pub async fn connect(cfg: &Config) -> Result<Db, RepositoryError> {
        sqlx::any::install_default_drivers();

        let driver = cfg.db_driver.to_lowercase();
        let (url, kind) = match driver.as_str() {
            "sqlite" | "sqlite3" => {
                let url = if cfg.db_database == ":memory:" {
                    "sqlite::memory:".to_string()
                } else {
                    format!("sqlite://{}?mode=rwc", cfg.db_database)
                };
                (url, DbKind::Sqlite)
            }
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
                return Err(RepositoryError(format!(
                    "DB_CONNECTION tidak dikenal: {other:?} (gunakan mysql atau sqlite)"
                )));
            }
        };

        // SQLite hanya mengizinkan satu penulis; satu koneksi menghindari
        // error "database is locked" pada beban bersamaan.
        let max_conns = if kind == DbKind::Sqlite { 1 } else { 10 };
        let pool = AnyPoolOptions::new()
            .max_connections(max_conns)
            .connect(&url)
            .await
            .map_err(|e| RepositoryError(format!("gagal terhubung ke database: {e}")))?;

        Ok(Db { pool, kind })
    }

    /// Dialek database dalam bentuk string ("mysql" atau "sqlite").
    pub fn kind_str(&self) -> &'static str {
        match self.kind {
            DbKind::MySql => "mysql",
            DbKind::Sqlite => "sqlite",
        }
    }

    /// Membuat seluruh tabel yang dibutuhkan bila belum ada.
    pub async fn migrate(&self) -> Result<(), RepositoryError> {
        let statements = match self.kind {
            DbKind::MySql => SCHEMA_MYSQL,
            DbKind::Sqlite => SCHEMA_SQLITE,
        };
        for stmt in statements {
            sqlx::query(stmt)
                .execute(&self.pool)
                .await
                .map_err(repo_err)?;
        }
        Ok(())
    }

    /// Menghapus seluruh tabel aplikasi (dipakai oleh flag -fresh).
    pub async fn drop_all(&self) -> Result<(), RepositoryError> {
        for table in ["sessions", "equipment", "categories", "users"] {
            sqlx::query(&format!("DROP TABLE IF EXISTS {table}"))
                .execute(&self.pool)
                .await
                .map_err(repo_err)?;
        }
        Ok(())
    }

    /// Menjalankan query SELECT yang mengembalikan satu baris dengan bind dinamis.
    pub async fn fetch_one(
        &self,
        sql: &str,
        binds: &[BindValue],
    ) -> Result<AnyRow, RepositoryError> {
        apply_binds(sqlx::query(sql), binds)
            .fetch_one(&self.pool)
            .await
            .map_err(repo_err)
    }

    /// Menjalankan query SELECT yang mengembalikan nol atau satu baris.
    pub async fn fetch_optional(
        &self,
        sql: &str,
        binds: &[BindValue],
    ) -> Result<Option<AnyRow>, RepositoryError> {
        apply_binds(sqlx::query(sql), binds)
            .fetch_optional(&self.pool)
            .await
            .map_err(repo_err)
    }

    /// Menjalankan query SELECT yang mengembalikan banyak baris dengan bind dinamis.
    pub async fn fetch_all(
        &self,
        sql: &str,
        binds: &[BindValue],
    ) -> Result<Vec<AnyRow>, RepositoryError> {
        apply_binds(sqlx::query(sql), binds)
            .fetch_all(&self.pool)
            .await
            .map_err(repo_err)
    }
}

/// Helper baca kolom dengan pesan error yang konsisten.
pub fn get_col<'r, T>(row: &'r AnyRow, column: &str) -> Result<T, RepositoryError>
where
    T: sqlx::Decode<'r, sqlx::Any> + sqlx::Type<sqlx::Any>,
{
    row.try_get::<T, _>(column).map_err(repo_err)
}
