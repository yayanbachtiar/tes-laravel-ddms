use std::collections::HashMap;
use std::sync::Arc;

use sqlx::Row;
use sqlx::any::AnyRow;

use super::db::{Db, now_string, repo_err};
use crate::domain::equipment::{STATUS_AKTIF, STATUS_NONAKTIF};
use crate::domain::errors::RepositoryError;
use crate::domain::user::{ROLE_ADMIN, ROLE_VIEWER};
use crate::infrastructure::logging::{Logger, fields};
use crate::usecase::ports::PasswordHasher;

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

/// Seeder mengisi data awal: 4 kategori, 2 akun uji, dan 8 peralatan contoh.
pub struct Seeder {
    db: Db,
    hasher: Arc<dyn PasswordHasher>,
    log: Logger,
}

impl Seeder {
    pub fn new(db: Db, hasher: Arc<dyn PasswordHasher>, log: Logger) -> Self {
        Self { db, hasher, log }
    }

    /// Menjalankan seeder secara idempoten (update-or-create) sehingga aman
    /// dijalankan berulang kali.
    pub async fn seed(&self) -> Result<(), RepositoryError> {
        let mut tx = self.db.pool.begin().await.map_err(repo_err)?;
        let now = now_string();

        let mut category_ids: HashMap<String, i64> = HashMap::new();
        for name in SEED_CATEGORIES {
            let existing: Option<AnyRow> = sqlx::query("SELECT id FROM categories WHERE name = ?")
                .bind(*name)
                .fetch_optional(&mut *tx)
                .await
                .map_err(repo_err)?;
            let id = match existing {
                Some(row) => row.try_get::<i64, _>("id").map_err(repo_err)?,
                None => {
                    sqlx::query(
                        "INSERT INTO categories (name, created_at, updated_at) VALUES (?, ?, ?)",
                    )
                    .bind(*name)
                    .bind(&now)
                    .bind(&now)
                    .execute(&mut *tx)
                    .await
                    .map_err(repo_err)?;
                    // Ambil ulang lewat SELECT agar id benar di MySQL maupun SQLite.
                    let inserted: AnyRow = sqlx::query("SELECT id FROM categories WHERE name = ?")
                        .bind(*name)
                        .fetch_one(&mut *tx)
                        .await
                        .map_err(repo_err)?;
                    inserted.try_get::<i64, _>("id").map_err(repo_err)?
                }
            };
            category_ids.insert((*name).to_string(), id);
        }

        for (name, email, role) in SEED_USERS {
            let hash = self.hasher.hash("password").map_err(RepositoryError)?;
            let existing: Option<AnyRow> =
                sqlx::query("SELECT id FROM users WHERE lower(email) = lower(?)")
                    .bind(*email)
                    .fetch_optional(&mut *tx)
                    .await
                    .map_err(repo_err)?;
            match existing {
                Some(row) => {
                    let id: i64 = row.try_get("id").map_err(repo_err)?;
                    sqlx::query(
                        "UPDATE users SET name = ?, role = ?, password = ?, updated_at = ? WHERE id = ?",
                    )
                    .bind(*name)
                    .bind(*role)
                    .bind(&hash)
                    .bind(&now)
                    .bind(id)
                    .execute(&mut *tx)
                    .await
                    .map_err(repo_err)?;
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
                    .await
                    .map_err(repo_err)?;
                }
            }
        }

        for (code, name, category, status) in SEED_EQUIPMENT {
            let category_id = *category_ids.get(*category).ok_or_else(|| {
                RepositoryError(format!("kategori seed tidak ditemukan: {category}"))
            })?;
            let existing: Option<AnyRow> = sqlx::query("SELECT id FROM equipment WHERE code = ?")
                .bind(*code)
                .fetch_optional(&mut *tx)
                .await
                .map_err(repo_err)?;
            match existing {
                Some(row) => {
                    let id: i64 = row.try_get("id").map_err(repo_err)?;
                    sqlx::query(
                        "UPDATE equipment SET name = ?, category_id = ?, status = ?, updated_at = ? WHERE id = ?",
                    )
                    .bind(*name)
                    .bind(category_id)
                    .bind(*status)
                    .bind(&now)
                    .bind(id)
                    .execute(&mut *tx)
                    .await
                    .map_err(repo_err)?;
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
                    .await
                    .map_err(repo_err)?;
                }
            }
        }

        tx.commit().await.map_err(repo_err)?;

        self.log.info(
            "database seeded",
            fields([
                ("event_action", serde_json::json!("database.seeded")),
                ("event_outcome", serde_json::json!("success")),
                ("categories", serde_json::json!(SEED_CATEGORIES.len())),
                ("users", serde_json::json!(SEED_USERS.len())),
                ("equipment", serde_json::json!(SEED_EQUIPMENT.len())),
            ]),
        );
        Ok(())
    }
}
