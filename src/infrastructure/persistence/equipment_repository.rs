use async_trait::async_trait;

use super::db::{BindValue, Db, get_col, now_string, repo_err};
use crate::domain::equipment::{
    ApiEquipment, Equipment, EquipmentFilter, EquipmentInput, EquipmentPage, PaginationMeta,
    Summary,
};
use crate::domain::errors::RepositoryError;
use crate::domain::repository::EquipmentRepository;

/// Implementasi [`EquipmentRepository`] berbasis SQL.
pub struct SqlEquipmentRepository {
    db: Db,
}

impl SqlEquipmentRepository {
    pub fn new(db: Db) -> Self {
        Self { db }
    }
}

fn map_equipment(row: &sqlx::any::AnyRow) -> Result<Equipment, RepositoryError> {
    Ok(Equipment {
        id: get_col(row, "id")?,
        code: get_col(row, "code")?,
        name: get_col(row, "name")?,
        category_id: get_col(row, "category_id")?,
        category_name: get_col(row, "category_name")?,
        status: get_col(row, "status")?,
    })
}

#[async_trait]
impl EquipmentRepository for SqlEquipmentRepository {
    async fn find_by_id(&self, id: i64) -> Result<Option<Equipment>, RepositoryError> {
        let row = self
            .db
            .fetch_optional(
                "SELECT e.id, e.code, e.name, e.category_id, COALESCE(c.name, '') AS category_name, e.status
                 FROM equipment e LEFT JOIN categories c ON c.id = e.category_id
                 WHERE e.id = ?",
                &[BindValue::Int(id)],
            )
            .await?;
        row.as_ref().map(map_equipment).transpose()
    }

    async fn code_exists(&self, code: &str, exclude_id: i64) -> Result<bool, RepositoryError> {
        let row = self
            .db
            .fetch_one(
                "SELECT COUNT(*) AS n FROM equipment WHERE code = ? AND id <> ?",
                &[
                    BindValue::Text(code.to_string()),
                    BindValue::Int(exclude_id),
                ],
            )
            .await?;
        let count: i64 = get_col(&row, "n")?;
        Ok(count > 0)
    }

    async fn create(&self, input: &EquipmentInput) -> Result<i64, RepositoryError> {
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
        .execute(&self.db.pool)
        .await
        .map_err(repo_err)?;

        if let Some(id) = result.last_insert_id() {
            if id > 0 {
                return Ok(id);
            }
        }
        // Sebagian backend (SQLite via Any) tidak mengisi last_insert_id;
        // ambil ulang berdasarkan kode yang unik.
        let row = self
            .db
            .fetch_one(
                "SELECT id FROM equipment WHERE code = ?",
                &[BindValue::Text(input.code.clone())],
            )
            .await?;
        get_col(&row, "id")
    }

    async fn update(&self, id: i64, input: &EquipmentInput) -> Result<(), RepositoryError> {
        sqlx::query(
            "UPDATE equipment SET code = ?, name = ?, category_id = ?, status = ?, updated_at = ? WHERE id = ?",
        )
        .bind(&input.code)
        .bind(&input.name)
        .bind(input.category_id)
        .bind(&input.status)
        .bind(now_string())
        .bind(id)
        .execute(&self.db.pool)
        .await
        .map_err(repo_err)?;
        Ok(())
    }

    async fn delete(&self, id: i64) -> Result<(), RepositoryError> {
        sqlx::query("DELETE FROM equipment WHERE id = ?")
            .bind(id)
            .execute(&self.db.pool)
            .await
            .map_err(repo_err)?;
        Ok(())
    }

    /// Query daftar peralatan lengkap dengan filter, ringkasan (sebelum
    /// pagination), dan metadata pagination.
    async fn list(&self, filter: &EquipmentFilter) -> Result<EquipmentPage, RepositoryError> {
        let mut where_parts: Vec<String> = Vec::new();
        let mut binds: Vec<BindValue> = Vec::new();

        if !filter.search.is_empty() {
            where_parts.push("(e.code LIKE ? OR e.name LIKE ?)".to_string());
            let pattern = format!("%{}%", filter.search);
            binds.push(BindValue::Text(pattern.clone()));
            binds.push(BindValue::Text(pattern));
        }
        if let Some(category_id) = filter.category_id {
            where_parts.push("e.category_id = ?".to_string());
            binds.push(BindValue::Int(category_id));
        }
        if !filter.status.is_empty() {
            where_parts.push("e.status = ?".to_string());
            binds.push(BindValue::Text(filter.status.clone()));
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
        let row = self.db.fetch_one(&summary_sql, &binds).await?;
        let summary = Summary {
            total: get_col(&row, "total")?,
            aktif: get_col(&row, "aktif")?,
            nonaktif: get_col(&row, "nonaktif")?,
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
            let mut list_binds = binds.clone();
            list_binds.push(BindValue::Int(filter.per_page));
            list_binds.push(BindValue::Int(offset));
            let rows = self.db.fetch_all(&list_sql, &list_binds).await?;
            for row in &rows {
                items.push(ApiEquipment {
                    id: get_col(row, "id")?,
                    code: get_col(row, "code")?,
                    name: get_col(row, "name")?,
                    category: get_col(row, "category")?,
                    category_id: get_col(row, "category_id")?,
                    status: get_col(row, "status")?,
                });
            }

            if !items.is_empty() {
                meta.from = Some(offset + 1);
                meta.to = Some(offset + items.len() as i64);
            }
        }

        Ok(EquipmentPage {
            items,
            meta,
            summary,
        })
    }
}
