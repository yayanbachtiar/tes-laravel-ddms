use async_trait::async_trait;

use super::category::Category;
use super::equipment::{Equipment, EquipmentFilter, EquipmentInput, EquipmentPage};
use super::errors::RepositoryError;
use super::session::Session;
use super::user::User;

/// Kontrak penyimpanan pengguna.
#[async_trait]
pub trait UserRepository: Send + Sync {
    async fn find_by_email(&self, email: &str) -> Result<Option<User>, RepositoryError>;
    async fn count(&self) -> Result<i64, RepositoryError>;
}

/// Kontrak penyimpanan kategori.
#[async_trait]
pub trait CategoryRepository: Send + Sync {
    async fn list(&self) -> Result<Vec<Category>, RepositoryError>;
    async fn exists(&self, id: i64) -> Result<bool, RepositoryError>;
}

/// Kontrak penyimpanan peralatan.
#[async_trait]
pub trait EquipmentRepository: Send + Sync {
    async fn find_by_id(&self, id: i64) -> Result<Option<Equipment>, RepositoryError>;
    async fn code_exists(&self, code: &str, exclude_id: i64) -> Result<bool, RepositoryError>;
    async fn create(&self, input: &EquipmentInput) -> Result<i64, RepositoryError>;
    async fn update(&self, id: i64, input: &EquipmentInput) -> Result<(), RepositoryError>;
    async fn delete(&self, id: i64) -> Result<(), RepositoryError>;
    async fn list(&self, filter: &EquipmentFilter) -> Result<EquipmentPage, RepositoryError>;
}

/// Kontrak penyimpanan sesi login.
#[async_trait]
pub trait SessionRepository: Send + Sync {
    async fn create(&self, session: &Session) -> Result<(), RepositoryError>;
    async fn find_with_user(
        &self,
        id: &str,
    ) -> Result<Option<(Session, Option<User>)>, RepositoryError>;
    async fn delete(&self, id: &str) -> Result<(), RepositoryError>;
    async fn set_flash(&self, id: &str, message: &str) -> Result<(), RepositoryError>;
    async fn take_flash(&self, id: &str) -> Result<Option<String>, RepositoryError>;
    async fn set_intended(&self, id: &str, url: &str) -> Result<(), RepositoryError>;
    async fn take_intended(&self, id: &str) -> Result<Option<String>, RepositoryError>;
}
