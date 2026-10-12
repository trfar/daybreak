// Importing Dependencies
use axum::{
    Router,
    routing::{get, post},
};
use dotenvy::{dotenv, var};
use std::sync::{Arc, Mutex};

#[tokio::main]
async fn main() {
    // Get Env Vars
    let (ip, port) = get_env_vars().unwrap();
    let net_bind = format!("{}:{}", ip, port);
    // Building the Routing Application
    let app = Router::new().route("/", get(|| async { "Hello, World!" }));
    // Instancing the Listner
    let listener = tokio::net::TcpListener::bind(&net_bind).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

fn get_env_vars() -> Result<(String, String), Box<dyn std::error::Error>> {
    dotenv()?;
    let port = var("PORT")?;
    let ip = var("IP_ADDRESS")?;
    Ok((ip, port))
}
