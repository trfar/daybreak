use askama::Template;
use axum::response::Html;

#[derive(Template)]
#[template(path = "core_page.html")]
struct CoreTemplate {
    title: String,
}

// Landing Page
pub async fn core() -> Html<String> {
    let core_page = CoreTemplate {
        title: "CORE".to_string(),
    };
    Html(core_page.render().unwrap())
}
