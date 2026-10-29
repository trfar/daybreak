#![cfg(feature = "ssr")]
use dotenvy::{dotenv, var};

// Function call for Importing Envionrment Variables
pub fn get_env_vars() -> Result<(String, String, String), Box<dyn std::error::Error>> {
    dotenv()?;
    let port = var("PORT")?;
    let ip = var("IP_ADDRESS")?;
    let passphrase = var("DB_PASSPHRASE")?;
    Ok((ip, port, passphrase))
}

pub fn get_db_passphrase() -> Result<String, Box<dyn std::error::Error>> {
    let passphrase =
        var("DB_PASSPHRASE").unwrap_or_else(|_| "default_development_key_change_me".to_string());
    Ok(passphrase)
}
