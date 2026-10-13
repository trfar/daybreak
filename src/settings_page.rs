use askama::Template;
use axum::response::Html;

#[derive(Template)]
#[template(path = "settings_page.html")]
struct SettingsTemplate {
    title: String,
}

// Settings Page for UI/UX
pub async fn settings() -> Html<String> {
    let settings_page = SettingsTemplate {
        title: "SETTINGS".to_string(),
    };
    Html(settings_page.render().unwrap())
}
