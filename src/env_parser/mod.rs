use dotenvy::{dotenv, var};

// Function call for Importing Envionrment Variables
pub fn get_env_vars() -> Result<(String, String), Box<dyn std::error::Error>> {
    dotenv()?;
    let site_addr = var("LEPTOS_SITE_ADDR")?;
    let passphrase = var("DB_PASSPHRASE")?;
    Ok((site_addr, passphrase))
}

#[cfg(feature = "ssr")]
pub fn get_db_passphrase() -> Result<String, Box<dyn std::error::Error>> {
    let passphrase =
        var("DB_PASSPHRASE").unwrap_or_else(|_| "default_development_key_change_me".to_string());
    Ok(passphrase)
}
