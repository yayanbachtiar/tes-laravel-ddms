use std::sync::Arc;

use serde_json::json;

use super::session::db_error_fields;
use crate::domain::category::Category;
use crate::domain::equipment::{
    Equipment, EquipmentFilter, EquipmentInput, EquipmentPage, STATUS_AKTIF, STATUS_NONAKTIF,
};
use crate::domain::errors::{FieldErrors, UseCaseError};
use crate::domain::repository::{CategoryRepository, EquipmentRepository};
use crate::infrastructure::logging::{Logger, fields};

/// Isian mentah form peralatan (sebelum divalidasi).
#[derive(Debug, Clone, Default)]
pub struct EquipmentForm {
    pub code: String,
    pub name: String,
    pub category_id: String,
    pub status: String,
}

/// Parameter query mentah daftar peralatan dari API.
#[derive(Debug, Clone, Default)]
pub struct EquipmentQuery {
    pub search: String,
    pub category_id: String,
    pub status: String,
    pub page: String,
    pub per_page: String,
}

/// EquipmentService menangani validasi dan operasi CRUD peralatan.
pub struct EquipmentService {
    equipment: Arc<dyn EquipmentRepository>,
    categories: Arc<dyn CategoryRepository>,
}

impl EquipmentService {
    pub fn new(
        equipment: Arc<dyn EquipmentRepository>,
        categories: Arc<dyn CategoryRepository>,
    ) -> Self {
        Self {
            equipment,
            categories,
        }
    }

    fn logger(&self, log: &Logger) -> Logger {
        log.named("equipment")
    }

    /// Mengembalikan seluruh kategori, terurut berdasarkan nama.
    pub async fn list_categories(&self, log: &Logger) -> Result<Vec<Category>, UseCaseError> {
        match self.categories.list().await {
            Ok(categories) => Ok(categories),
            Err(err) => {
                self.logger(log)
                    .error("failed to list categories", db_error_fields(&err));
                Err(UseCaseError::Repository(err))
            }
        }
    }

    /// Mengambil satu peralatan berdasarkan id. Bila tidak ada, dikembalikan
    /// [`UseCaseError::NotFound`].
    pub async fn get(&self, log: &Logger, id: i64) -> Result<Equipment, UseCaseError> {
        match self.equipment.find_by_id(id).await {
            Ok(Some(equipment)) => Ok(equipment),
            Ok(None) => Err(UseCaseError::NotFound),
            Err(err) => {
                let mut f = db_error_fields(&err);
                f.insert("equipment_id".into(), json!(id));
                self.logger(log).error("failed to find equipment", f);
                Err(UseCaseError::Repository(err))
            }
        }
    }

    /// Memvalidasi lalu menyimpan peralatan baru.
    pub async fn create(
        &self,
        log: &Logger,
        form: EquipmentForm,
    ) -> Result<Equipment, UseCaseError> {
        let logger = self.logger(log);
        let (input, errs) = self.validate(log, &form, 0).await?;
        if !errs.is_empty() {
            logger.info(
                "equipment create rejected",
                fields([
                    ("event_action", json!("equipment.create")),
                    ("event_outcome", json!("failure")),
                    ("reason", json!("validation_failed")),
                    ("invalid_fields", json!(errs.keys())),
                ]),
            );
            return Err(UseCaseError::Validation(errs));
        }

        let id = match self.equipment.create(&input).await {
            Ok(id) => id,
            Err(err) => {
                let mut f = db_error_fields(&err);
                f.insert("event_action".into(), json!("equipment.create"));
                f.insert("event_outcome".into(), json!("failure"));
                f.insert("equipment_code".into(), json!(input.code));
                logger.error("failed to create equipment", f);
                return Err(UseCaseError::Repository(err));
            }
        };

        logger.info(
            "equipment created",
            fields([
                ("event_action", json!("equipment.create")),
                ("event_outcome", json!("success")),
                ("equipment_id", json!(id)),
                ("equipment_code", json!(input.code)),
            ]),
        );

        Ok(Equipment {
            id,
            code: input.code,
            name: input.name,
            category_id: input.category_id,
            category_name: String::new(),
            status: input.status,
        })
    }

    /// Memvalidasi lalu memperbarui peralatan yang sudah ada.
    pub async fn update(
        &self,
        log: &Logger,
        id: i64,
        form: EquipmentForm,
    ) -> Result<Equipment, UseCaseError> {
        let logger = self.logger(log);
        let existing = self.get(log, id).await?;

        let (input, errs) = self.validate(log, &form, existing.id).await?;
        if !errs.is_empty() {
            logger.info(
                "equipment update rejected",
                fields([
                    ("event_action", json!("equipment.update")),
                    ("event_outcome", json!("failure")),
                    ("reason", json!("validation_failed")),
                    ("invalid_fields", json!(errs.keys())),
                    ("equipment_id", json!(existing.id)),
                ]),
            );
            return Err(UseCaseError::Validation(errs));
        }

        if let Err(err) = self.equipment.update(existing.id, &input).await {
            let mut f = db_error_fields(&err);
            f.insert("event_action".into(), json!("equipment.update"));
            f.insert("event_outcome".into(), json!("failure"));
            f.insert("equipment_id".into(), json!(existing.id));
            f.insert("equipment_code".into(), json!(input.code));
            logger.error("failed to update equipment", f);
            return Err(UseCaseError::Repository(err));
        }

        logger.info(
            "equipment updated",
            fields([
                ("event_action", json!("equipment.update")),
                ("event_outcome", json!("success")),
                ("equipment_id", json!(existing.id)),
                ("equipment_code", json!(input.code)),
            ]),
        );

        Ok(Equipment {
            id: existing.id,
            code: input.code,
            name: input.name,
            category_id: input.category_id,
            category_name: existing.category_name,
            status: input.status,
        })
    }

    /// Menghapus peralatan berdasarkan id.
    pub async fn delete(&self, log: &Logger, id: i64) -> Result<(), UseCaseError> {
        let logger = self.logger(log);
        let existing = self.get(log, id).await?;

        if let Err(err) = self.equipment.delete(existing.id).await {
            let mut f = db_error_fields(&err);
            f.insert("event_action".into(), json!("equipment.delete"));
            f.insert("event_outcome".into(), json!("failure"));
            f.insert("equipment_id".into(), json!(existing.id));
            f.insert("equipment_code".into(), json!(existing.code));
            logger.error("failed to delete equipment", f);
            return Err(UseCaseError::Repository(err));
        }

        logger.info(
            "equipment deleted",
            fields([
                ("event_action", json!("equipment.delete")),
                ("event_outcome", json!("success")),
                ("equipment_id", json!(existing.id)),
                ("equipment_code", json!(existing.code)),
            ]),
        );
        Ok(())
    }

    /// Memvalidasi parameter query lalu mengambil daftar peralatan lengkap
    /// dengan filter, ringkasan, dan pagination.
    pub async fn search(
        &self,
        log: &Logger,
        query: EquipmentQuery,
    ) -> Result<EquipmentPage, UseCaseError> {
        let logger = self.logger(log);
        let mut errs = FieldErrors::new();

        let search = query.search.trim().to_string();
        if search.chars().count() > 100 {
            errs.insert("search", "Pencarian maksimal 100 karakter.");
        }

        let mut category_id: Option<i64> = None;
        let raw_category = query.category_id.trim();
        if !raw_category.is_empty() {
            let mut exists = false;
            let parsed = raw_category.parse::<i64>().ok().filter(|id| *id > 0);
            if let Some(id) = parsed {
                match self.categories.exists(id).await {
                    Ok(found) => exists = found,
                    Err(err) => {
                        let mut f = db_error_fields(&err);
                        f.insert("category_id".into(), json!(id));
                        logger.error("failed to check category", f);
                    }
                }
            }
            if exists {
                category_id = parsed;
            } else {
                errs.insert("category_id", "Kategori yang dipilih tidak valid.");
            }
        }

        let status = query.status.trim().to_string();
        if !status.is_empty() && status != STATUS_AKTIF && status != STATUS_NONAKTIF {
            errs.insert("status", "Status harus aktif atau nonaktif.");
        }

        let mut page: i64 = 1;
        let raw_page = query.page.trim();
        if !raw_page.is_empty() {
            match raw_page.parse::<i64>() {
                Ok(n) if n >= 1 => page = n,
                _ => errs.insert("page", "Halaman minimal 1."),
            }
        }

        let mut per_page: i64 = 8;
        let raw_per_page = query.per_page.trim();
        if !raw_per_page.is_empty() {
            match raw_per_page.parse::<i64>() {
                Ok(n) if (1..=50).contains(&n) => per_page = n,
                _ => errs.insert("per_page", "Jumlah per halaman antara 1 sampai 50."),
            }
        }

        if !errs.is_empty() {
            logger.info(
                "equipment list rejected",
                fields([
                    ("event_action", json!("equipment.list")),
                    ("event_outcome", json!("failure")),
                    ("reason", json!("validation_failed")),
                    ("invalid_fields", json!(errs.keys())),
                ]),
            );
            return Err(UseCaseError::Validation(errs));
        }

        let filter = EquipmentFilter {
            search,
            category_id,
            status,
            page,
            per_page,
        };
        match self.equipment.list(&filter).await {
            Ok(result) => Ok(result),
            Err(err) => {
                self.logger(log)
                    .error("failed to list equipment", db_error_fields(&err));
                Err(UseCaseError::Repository(err))
            }
        }
    }

    /// Menerapkan aturan validasi backend yang sama dengan EquipmentRequest
    /// Laravel. `exclude_id` adalah id data yang sedang diubah agar kode milik
    /// data itu sendiri tidak dianggap duplikat.
    async fn validate(
        &self,
        log: &Logger,
        form: &EquipmentForm,
        exclude_id: i64,
    ) -> Result<(EquipmentInput, FieldErrors), UseCaseError> {
        let logger = self.logger(log);
        let mut errs = FieldErrors::new();
        let code = form.code.trim().to_string();
        let name = form.name.trim().to_string();
        let status = form.status.trim().to_string();
        let raw_category = form.category_id.trim();
        let mut category_id = 0i64;

        if code.is_empty() {
            errs.insert("code", "Kode peralatan wajib diisi.");
        } else if code.chars().count() > 50 {
            errs.insert("code", "Kode peralatan maksimal 50 karakter.");
        } else {
            match self.equipment.code_exists(&code, exclude_id).await {
                Ok(true) => {
                    errs.insert("code", "Kode peralatan sudah digunakan, gunakan kode lain.");
                }
                Ok(false) => {}
                Err(err) => {
                    logger.error("failed to check equipment code", db_error_fields(&err));
                    errs.insert("code", "Kode peralatan gagal diperiksa, coba lagi.");
                }
            }
        }

        if name.is_empty() {
            errs.insert("name", "Nama peralatan wajib diisi.");
        } else if name.chars().count() > 255 {
            errs.insert("name", "Nama peralatan maksimal 255 karakter.");
        }

        if raw_category.is_empty() {
            errs.insert("category_id", "Kategori wajib dipilih.");
        } else {
            match raw_category.parse::<i64>() {
                Ok(id) if id >= 1 => match self.categories.exists(id).await {
                    Ok(true) => category_id = id,
                    Ok(false) => {
                        errs.insert("category_id", "Kategori yang dipilih tidak valid.");
                    }
                    Err(err) => {
                        let mut f = db_error_fields(&err);
                        f.insert("category_id".into(), json!(id));
                        logger.error("failed to check category", f);
                        errs.insert("category_id", "Kategori yang dipilih tidak valid.");
                    }
                },
                _ => {
                    errs.insert("category_id", "Kategori yang dipilih tidak valid.");
                }
            }
        }

        if status.is_empty() {
            errs.insert("status", "Status wajib dipilih.");
        } else if status != STATUS_AKTIF && status != STATUS_NONAKTIF {
            errs.insert("status", "Status harus aktif atau nonaktif.");
        }

        Ok((
            EquipmentInput {
                code,
                name,
                category_id,
                status,
            },
            errs,
        ))
    }
}
