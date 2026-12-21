use std::collections::BTreeMap;
use std::fmt;

/// Kesalahan validasi per field dengan pesan siap tampil.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FieldErrors(pub BTreeMap<String, String>);

impl FieldErrors {
    pub fn new() -> Self {
        Self(BTreeMap::new())
    }

    pub fn insert(&mut self, field: &str, message: &str) {
        self.0.insert(field.to_string(), message.to_string());
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn get(&self, field: &str) -> Option<&String> {
        self.0.get(field)
    }

    /// Nama field yang gagal, terurut abjad dan dipisahkan koma (dipakai
    /// sebagai field log `invalid_fields`).
    pub fn keys(&self) -> String {
        self.0.keys().cloned().collect::<Vec<_>>().join(",")
    }
}

impl fmt::Display for FieldErrors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let parts: Vec<String> = self.0.iter().map(|(k, v)| format!("{k}: {v}")).collect();
        write!(f, "validasi gagal ({})", parts.join("; "))
    }
}

impl std::error::Error for FieldErrors {}

/// Kesalahan dari lapisan penyimpanan (database).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositoryError(pub String);

impl fmt::Display for RepositoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for RepositoryError {}

/// Kesalahan yang dikenali lapisan usecase.
#[derive(Debug)]
pub enum UseCaseError {
    Validation(FieldErrors),
    NotFound,
    Repository(RepositoryError),
}

impl fmt::Display for UseCaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UseCaseError::Validation(errors) => write!(f, "{errors}"),
            UseCaseError::NotFound => write!(f, "data tidak ditemukan"),
            UseCaseError::Repository(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for UseCaseError {}

impl From<RepositoryError> for UseCaseError {
    fn from(err: RepositoryError) -> Self {
        UseCaseError::Repository(err)
    }
}
