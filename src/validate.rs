use std::collections::HashMap;

use serde::Deserialize;

use crate::db::Db;
use crate::models::{EquipmentInput, STATUS_AKTIF, STATUS_NONAKTIF};

/// Isian form peralatan. Semua field opsional saat deserialisasi agar
/// pemeriksaan otorisasi dan validasi ditangani aplikasi (bukan framework).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct EquipmentForm {
    #[serde(default)]
    pub _token: String,
    #[serde(default)]
    pub _method: Option<String>,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub category_id: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
}

impl EquipmentForm {
    pub fn token(&self) -> &str {
        &self._token
    }

    pub fn method_override(&self) -> Option<String> {
        self._method.clone()
    }

    pub fn code(&self) -> String {
        self.code.as_deref().unwrap_or("").trim().to_string()
    }

    pub fn name(&self) -> String {
        self.name.as_deref().unwrap_or("").trim().to_string()
    }

    pub fn category_id(&self) -> String {
        self.category_id.as_deref().unwrap_or("").trim().to_string()
    }

    pub fn status(&self) -> String {
        self.status.as_deref().unwrap_or("").trim().to_string()
    }
}

/// Nilai form yang ditampilkan kembali di halaman (saat error atau edit).
#[derive(Debug, Clone, Default)]
pub struct FormValues {
    pub code: String,
    pub name: String,
    pub category_id: String,
    pub status: String,
}

impl FormValues {
    pub fn from_form(form: &EquipmentForm) -> Self {
        FormValues {
            code: form.code(),
            name: form.name(),
            category_id: form.category_id(),
            status: form.status(),
        }
    }

    pub fn for_create() -> Self {
        FormValues {
            status: STATUS_AKTIF.to_string(),
            ..Default::default()
        }
    }
}

pub fn is_valid_email(value: &str) -> bool {
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };
    if local.is_empty() || domain.is_empty() || domain.contains('@') {
        return false;
    }
    if local.chars().any(char::is_whitespace) || domain.chars().any(char::is_whitespace) {
        return false;
    }
    domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.')
}

/// Menerapkan aturan validasi backend yang sama dengan EquipmentRequest
/// Laravel. `exclude_id` adalah id data yang sedang diubah agar kode milik
/// data itu sendiri tidak dianggap duplikat.
pub async fn validate_equipment(
    db: &Db,
    form: &EquipmentForm,
    exclude_id: Option<i64>,
) -> (EquipmentInput, HashMap<String, String>) {
    let mut errors: HashMap<String, String> = HashMap::new();
    let code = form.code();
    let name = form.name();
    let category_raw = form.category_id();
    let status = form.status();

    if code.is_empty() {
        errors.insert("code".into(), "Kode peralatan wajib diisi.".into());
    } else if code.chars().count() > 50 {
        errors.insert("code".into(), "Kode peralatan maksimal 50 karakter.".into());
    } else {
        match db.equipment_code_exists(&code, exclude_id).await {
            Ok(true) => {
                errors.insert(
                    "code".into(),
                    "Kode peralatan sudah digunakan, gunakan kode lain.".into(),
                );
            }
            Ok(false) => {}
            Err(_) => {
                errors.insert(
                    "code".into(),
                    "Kode peralatan gagal diperiksa, coba lagi.".into(),
                );
            }
        }
    }

    if name.is_empty() {
        errors.insert("name".into(), "Nama peralatan wajib diisi.".into());
    } else if name.chars().count() > 255 {
        errors.insert(
            "name".into(),
            "Nama peralatan maksimal 255 karakter.".into(),
        );
    }

    let mut category_id = 0i64;
    if category_raw.is_empty() {
        errors.insert("category_id".into(), "Kategori wajib dipilih.".into());
    } else {
        match category_raw.parse::<i64>() {
            Ok(id) if id > 0 && db.category_exists(id).await.unwrap_or(false) => {
                category_id = id;
            }
            _ => {
                errors.insert(
                    "category_id".into(),
                    "Kategori yang dipilih tidak valid.".into(),
                );
            }
        }
    }

    if status.is_empty() {
        errors.insert("status".into(), "Status wajib dipilih.".into());
    } else if status != STATUS_AKTIF && status != STATUS_NONAKTIF {
        errors.insert("status".into(), "Status harus aktif atau nonaktif.".into());
    }

    let input = EquipmentInput {
        code,
        name,
        category_id,
        status,
    };
    (input, errors)
}
