use dotenvy::{dotenv, var};

// Function call for Importing Envionrment Variables
pub fn get_env_vars() -> Result<(String, String), Box<dyn std::error::Error>> {
    dotenv()?;
    let port = var("PORT")?;
    let ip = var("IP_ADDRESS")?;
    Ok((ip, port))
}
