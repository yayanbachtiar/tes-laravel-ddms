use serde::Serialize;
use sqlx::FromRow;

pub const ROLE_ADMIN: &str = "admin";
pub const ROLE_VIEWER: &str = "viewer";

pub const STATUS_AKTIF: &str = "aktif";
pub const STATUS_NONAKTIF: &str = "nonaktif";

/// Pengguna aplikasi dengan salah satu peran: admin atau viewer.
#[derive(Debug, Clone, FromRow)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub role: String,
    pub password: String,
}

impl User {
    pub fn is_admin(&self) -> bool {
        self.role == ROLE_ADMIN
    }
}

/// Kategori peralatan (Elektronik, Furnitur, dst.).
#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Category {
    pub id: i64,
    pub name: String,
}

/// Satu baris data peralatan (beserta nama kategorinya).
#[derive(Debug, Clone, FromRow)]
pub struct Equipment {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub category_id: i64,
    pub category_name: String,
    pub status: String,
}

/// Data peralatan yang sudah tervalidasi dan siap disimpan.
#[derive(Debug, Clone)]
pub struct EquipmentInput {
    pub code: String,
    pub name: String,
    pub category_id: i64,
    pub status: String,
}

/// Parameter query daftar peralatan (dipakai API).
#[derive(Debug, Clone, Default)]
pub struct EquipmentFilter {
    pub search: String,
    pub category_id: Option<i64>,
    pub status: String,
    pub page: i64,
    pub per_page: i64,
}

/// Satu item peralatan pada respons JSON.
#[derive(Debug, Clone, FromRow, Serialize)]
pub struct ApiEquipment {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub category: String,
    pub category_id: i64,
    pub status: String,
}

/// Format meta pagination yang sama dengan Laravel.
#[derive(Debug, Clone, Serialize)]
pub struct PaginationMeta {
    pub current_page: i64,
    pub last_page: i64,
    pub per_page: i64,
    pub total: i64,
    pub from: Option<i64>,
    pub to: Option<i64>,
}

/// Ringkasan hasil filter (sebelum pagination).
#[derive(Debug, Clone, Serialize)]
pub struct Summary {
    pub total: i64,
    pub aktif: i64,
    pub nonaktif: i64,
}

/// Sesi login yang disimpan di tabel sessions.
#[derive(Debug, Clone, FromRow)]
pub struct Session {
    pub id: String,
    pub user_id: Option<i64>,
    pub csrf_token: String,
    pub flash_success: Option<String>,
    pub intended_url: Option<String>,
    pub expires_at: String,
}
