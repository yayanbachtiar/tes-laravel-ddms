use serde::Serialize;

pub const STATUS_AKTIF: &str = "aktif";
pub const STATUS_NONAKTIF: &str = "nonaktif";

/// Satu baris data peralatan (beserta nama kategorinya).
#[derive(Debug, Clone)]
pub struct Equipment {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub category_id: i64,
    pub category_name: String,
    pub status: String,
}

impl Equipment {
    pub fn is_active(&self) -> bool {
        self.status == STATUS_AKTIF
    }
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
#[derive(Debug, Clone, Serialize)]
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

/// Hasil query daftar peralatan: item halaman saat ini, metadata pagination,
/// dan ringkasan seluruh hasil filter.
#[derive(Debug, Clone, Serialize)]
pub struct EquipmentPage {
    pub items: Vec<ApiEquipment>,
    pub meta: PaginationMeta,
    pub summary: Summary,
}
