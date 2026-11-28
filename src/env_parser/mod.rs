use dotenvy::{dotenv, var};

// Function call for Importing Envionrment Variables
pub fn get_env_vars() -> Result<String, Box<dyn std::error::Error>> {
    dotenv().ok(); // .env is optional; real environment variables win anyway
    Ok(var("LEPTOS_SITE_ADDR")?)
}
