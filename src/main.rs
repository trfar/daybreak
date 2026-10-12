// Importing Dependencies
use axum::{
    Router,
    routing::{get, post},
};
use dotenvy::{dotenv, var};
use std::sync::{Arc, Mutex};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenv()?;
    let port = var("PORT")?;
    let ip = var("IP_ADDRESS")?;
    println!("PORT: {}", port);
    println!("IP_ADDRESS: {}", ip);
    Ok(())
}
