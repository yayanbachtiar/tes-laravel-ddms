use std::collections::HashMap;
use std::env;
use std::fs;

/// Versi aplikasi yang ikut dicatat pada setiap baris log.
pub const VERSION: &str = "1.0.0";

/// Konfigurasi aplikasi yang dibaca dari environment variable (dan file .env).
#[derive(Debug, Clone)]
pub struct Config {
    pub app_name: String,
    pub env: String, // APP_ENV, mis. development | staging | production
    pub addr: String,
    pub db_driver: String, // "mysql" atau "sqlite"
    pub db_host: String,
    pub db_port: String,
    pub db_database: String,
    pub db_username: String,
    pub db_password: String,
    pub session_lifetime_secs: i64,
    pub remember_lifetime_secs: i64,
    pub cookie_name: String,
    pub bcrypt_cost: u32,
    pub log_level: String,           // debug | info | warn | error
    pub log_format: String,          // json | text
    pub gcp_project: Option<String>, // GOOGLE_CLOUD_PROJECT (opsional)
}

fn read_dotenv(path: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Ok(content) = fs::read_to_string(path) else {
        return map;
    };
    for raw in content.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, val)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().to_string();
        let mut val = val.trim().to_string();
        if val.len() >= 2
            && ((val.starts_with('"') && val.ends_with('"'))
                || (val.starts_with('\'') && val.ends_with('\'')))
        {
            val = val[1..val.len() - 1].to_string();
        }
        map.insert(key, val);
    }
    map
}

fn env_or(dotenv: &HashMap<String, String>, key: &str, fallback: &str) -> String {
    if let Ok(v) = env::var(key) {
        if !v.is_empty() {
            return v;
        }
    }
    if let Some(v) = dotenv.get(key) {
        if !v.is_empty() {
            return v.clone();
        }
    }
    fallback.to_string()
}

/// Membaca konfigurasi dari environment; file `.env` (bila ada) dipakai
/// sebagai nilai awal tanpa menimpa environment variable yang sudah di-set.
pub fn load_config() -> Config {
    let dotenv = read_dotenv(".env");
    let driver = env_or(&dotenv, "DB_CONNECTION", "mysql").to_lowercase();

    let default_db = if driver == "sqlite" || driver == "sqlite3" {
        "katalog.sqlite"
    } else {
        "katalog_peralatan"
    };

    let addr = {
        let explicit = env_or(&dotenv, "APP_ADDR", "");
        if !explicit.is_empty() {
            explicit
        } else {
            format!(":{}", env_or(&dotenv, "PORT", "8000"))
        }
    };

    let lifetime: i64 = env_or(&dotenv, "SESSION_LIFETIME", "120")
        .parse()
        .ok()
        .filter(|n| *n > 0)
        .unwrap_or(120);

    let cost: u32 = env_or(&dotenv, "BCRYPT_ROUNDS", "12")
        .parse()
        .ok()
        .filter(|n| (4..=31).contains(n))
        .unwrap_or(12);

    let gcp_project = env_or(&dotenv, "GOOGLE_CLOUD_PROJECT", "");
    let gcp_project = if gcp_project.is_empty() {
        None
    } else {
        Some(gcp_project)
    };

    Config {
        app_name: env_or(&dotenv, "APP_NAME", "Katalog Peralatan Kantor"),
        env: env_or(&dotenv, "APP_ENV", "development"),
        addr,
        db_driver: driver,
        db_host: env_or(&dotenv, "DB_HOST", "127.0.0.1"),
        db_port: env_or(&dotenv, "DB_PORT", "3306"),
        db_database: env_or(&dotenv, "DB_DATABASE", default_db),
        db_username: env_or(&dotenv, "DB_USERNAME", "root"),
        db_password: env_or(&dotenv, "DB_PASSWORD", ""),
        session_lifetime_secs: lifetime * 60,
        remember_lifetime_secs: 30 * 24 * 3600,
        cookie_name: env_or(&dotenv, "SESSION_COOKIE", "katalog_session"),
        bcrypt_cost: cost,
        log_level: env_or(&dotenv, "LOG_LEVEL", "info"),
        log_format: env_or(&dotenv, "LOG_FORMAT", "json"),
        gcp_project,
    }
}

impl Config {
    /// Konfigurasi ringan untuk tes otomatis.
    pub fn for_tests() -> Self {
        Config {
            app_name: "Katalog Peralatan Kantor (Test)".to_string(),
            env: "test".to_string(),
            addr: ":0".to_string(),
            db_driver: "sqlite".to_string(),
            db_host: "127.0.0.1".to_string(),
            db_port: "3306".to_string(),
            db_database: ":memory:".to_string(),
            db_username: "root".to_string(),
            db_password: String::new(),
            session_lifetime_secs: 3600,
            remember_lifetime_secs: 24 * 3600,
            cookie_name: "katalog_session".to_string(),
            bcrypt_cost: 4,
            log_level: "debug".to_string(),
            log_format: "json".to_string(),
            gcp_project: None,
        }
    }
}
