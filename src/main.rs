// Importing Crate Files
mod core_page;
mod env_parser;
mod settings_page;
// Importing Dependencies
use axum::{
    Router,
    routing::{get, post},
};

#[tokio::main]
async fn main() {
    // Get Env Vars & Format IP-Port for Socket Binding
    let (ip, port) = env_parser::get_env_vars().unwrap();
    let net_bind = format!("{}:{}", ip, port);
    // Building the Routing Application
    let app = Router::new()
        .route("/", get(core_page::core))
        .route("/settings", get(settings_page::settings));
    // Instancing the Listner
    let listener = tokio::net::TcpListener::bind(&net_bind).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
