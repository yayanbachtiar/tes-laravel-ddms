use minijinja::{Environment, Value};

/// Memuat seluruh template HTML (di-embed ke binary saat kompilasi).
pub fn build_env() -> Environment<'static> {
    let mut env = Environment::new();
    env.add_template("layout.html", include_str!("../templates/layout.html"))
        .expect("template layout.html tidak valid");
    env.add_template("login.html", include_str!("../templates/login.html"))
        .expect("template login.html tidak valid");
    env.add_template(
        "equipment_index.html",
        include_str!("../templates/equipment_index.html"),
    )
    .expect("template equipment_index.html tidak valid");
    env.add_template(
        "equipment_create.html",
        include_str!("../templates/equipment_create.html"),
    )
    .expect("template equipment_create.html tidak valid");
    env.add_template(
        "equipment_edit.html",
        include_str!("../templates/equipment_edit.html"),
    )
    .expect("template equipment_edit.html tidak valid");
    env.add_template(
        "equipment_form.html",
        include_str!("../templates/equipment_form.html"),
    )
    .expect("template equipment_form.html tidak valid");
    env
}

pub fn render(
    env: &Environment<'static>,
    template: &str,
    ctx: serde_json::Value,
) -> Result<String, minijinja::Error> {
    let value = Value::from_serialize(&ctx);
    env.get_template(template)?.render(value)
}
