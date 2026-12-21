use minijinja::{Environment, Value};

/// Memuat seluruh template HTML (di-embed ke binary saat kompilasi).
pub fn build_env() -> Result<Environment<'static>, String> {
    let mut env = Environment::new();
    let templates: [(&str, &str); 6] = [
        ("layout.html", include_str!("templates/layout.html")),
        ("login.html", include_str!("templates/login.html")),
        (
            "equipment_index.html",
            include_str!("templates/equipment_index.html"),
        ),
        (
            "equipment_create.html",
            include_str!("templates/equipment_create.html"),
        ),
        (
            "equipment_edit.html",
            include_str!("templates/equipment_edit.html"),
        ),
        (
            "equipment_form.html",
            include_str!("templates/equipment_form.html"),
        ),
    ];
    for (name, source) in templates {
        env.add_template(name, source)
            .map_err(|err| format!("template {name} tidak valid: {err}"))?;
    }
    Ok(env)
}

pub fn render(
    env: &Environment<'static>,
    template: &str,
    ctx: serde_json::Value,
) -> Result<String, minijinja::Error> {
    let value = Value::from_serialize(&ctx);
    env.get_template(template)?.render(value)
}
