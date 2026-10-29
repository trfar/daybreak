#![cfg(feature = "ssr")]
use leptos::prelude::*;
use serde::{Deserialize, Serialize};

//DB Add Machine Function
#[server(endpoint = "/api/new_machine")]
pub async fn new_machine(
    name: String,
    ip_address: String,
    mac_address: String,
) -> Result<(), ServerFnError> {
    // Fresh Rusqlite Connection With Passphrase Decryption
    let rsql = open_db()?;
    rsql.execute(
        "INSERT INTO topology (name, ip_address, mac_address) VALUES (?1, ?2, ?3)",
        rusqlite::params![name, ip_address, mac_address],
    )
    .map_err(ServerFnError::new)?;

    Ok(())
}

//DB Remove Machine Function
#[server(endpoint = "/api/del_machine")]
pub async fn del_machine(id: i32) -> Result<(), ServerFnError> {
    // Fresh Rusqlite Connection with Passphrase Decryption
    let rsql = open_db()?;
    rsql.execute("DELETE FROM topology WHERE id = ?1", rusqlite::params![id])
        .map_err(ServerFnError::new)?;

    Ok(())
}

//DB Fetch Machine Data for Leptos to Display
#[server(endpoint = "/api/get_machines")]
pub async fn get_machines() -> Result<Vec<Machine>, ServerFnError> {
    //Open DB
    let rsql = open_db()?;
    // Fetch Entries
    let mut stmt = rsql
        .prepare("SELECT id, name, ip_address, mac_address FROM topology")
        .map_err(ServerFnError::new)?;
    // Iterate Through Entries
    let machine_iter = stmt
        .query_map([], |row| {
            Ok(Machine {
                id: row.get(0)?,
                name: row.get(1)?,
                ip_address: row.get(2)?,
                mac_address: row.get(3)?,
            })
        })
        .map_err(ServerFnError::new)?;
    // Sanetize into a Vector for Upstream
    let mut machines = Vec::new();
    for machine in machine_iter {
        machines.push(machine.map_err(ServerFnError::new)?);
    }

    Ok(machines)
}

// Struct for Sending Machine Data
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Machine {
    pub id: i32,
    pub name: String,
    pub ip_address: String,
    pub mac_address: String,
}

// Helper to Open & Decrupt SQLite Correctly
fn open_db() -> Result<rusqlite::Connection, ServerFnError> {
    let rsql = rusqlite::Connection::open("topology.db").map_err(ServerFnError::new)?;
    let passphrase = crate::env_parser::get_db_passphrase().map_err(ServerFnError::new)?;
    rsql.pragma_update(None, "key", passphrase)
        .map_err(ServerFnError::new)?;
    Ok(rsql)
}
