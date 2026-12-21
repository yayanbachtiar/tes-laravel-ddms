use serde_json::{Value, json};

use super::AppState;
use super::context::SessionContext;
use crate::domain::user::User;
use crate::infrastructure::logging::RequestContext;

/// Huruf awal nama pengguna untuk avatar (mis. "Admin" -> "A").
pub fn initial(name: &str) -> String {
    name.trim()
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect::<String>())
        .unwrap_or_else(|| "?".to_string())
}

/// Menyisipkan key ke objek JSON konteks template.
pub fn set(ctx: &mut Value, key: &str, value: Value) {
    if let Some(obj) = ctx.as_object_mut() {
        obj.insert(key.to_string(), value);
    }
}

fn user_value(u: &User) -> Value {
    json!({
        "id": u.id,
        "name": u.name,
        "email": u.email,
        "role": u.role,
        "initial": initial(&u.name),
        "role_label": if u.is_admin() { "Admin" } else { "Viewer" },
    })
}

/// Konteks dasar template: data pengguna, token CSRF, dan pesan flash.
pub async fn base_context(
    state: &AppState,
    rc: &RequestContext,
    sess: &Option<SessionContext>,
    title: &str,
) -> Value {
    let user = sess.as_ref().and_then(|ctx| ctx.user.as_ref());
    let is_admin = user.map(|u| u.is_admin()).unwrap_or(false);

    let (csrf, flash_success) = match sess.as_ref() {
        Some(ctx) => {
            let flash = state
                .sessions
                .take_flash(&rc.logger, &ctx.session.id)
                .await
                .ok()
                .flatten();
            (ctx.session.csrf_token.clone(), flash)
        }
        None => (String::new(), None),
    };

    json!({
        "title": title,
        "user": user.map(user_value),
        "is_admin": is_admin,
        "nav_equipment": false,
        "csrf": csrf,
        "flash_success": flash_success,
        "old_email": "",
        "errors": {},
    })
}
