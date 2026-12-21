use serde::Serialize;

/// Kategori peralatan (Elektronik, Furnitur, dst.).
#[derive(Debug, Clone, Serialize)]
pub struct Category {
    pub id: i64,
    pub name: String,
}
