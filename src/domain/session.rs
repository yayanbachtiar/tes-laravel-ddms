/// Sesi login yang disimpan di tabel sessions.
#[derive(Debug, Clone)]
pub struct Session {
    pub id: String,
    pub user_id: Option<i64>,
    pub csrf_token: String,
    pub flash_success: Option<String>,
    pub intended_url: Option<String>,
    pub expires_at: String,
}
