use leptos::prelude::*;
use serde::{Deserialize, Serialize};

// Struct for Sending Machine Data
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Machine {
    pub id: i64,
    pub name: String,
    pub ip_address: String,
    pub mac_address: String,
}

//DB Add Machine Function
#[server(name = NewMachine, prefix = "/api", endpoint = "new_machine")]
pub async fn new_machine(
    name: String,
    ip_address: String,
    mac_address: String,
) -> Result<(), ServerFnError> {
    // Pull SQLite from Context
    let db = open_sqlite()?;
    let rsql = db
        .lock()
        .map_err(|_| ServerFnError::new("SQLite Lock Error"))?;
    rsql.execute(
        "INSERT INTO machines (name, ip_address, mac_address) VALUES (?1, ?2, ?3)",
        rusqlite::params![name, ip_address, mac_address],
    )
    .map_err(ServerFnError::new)?;

    Ok(())
}

//DB Remove Machine Function
#[server(name=DelMachine, prefix = "/api", endpoint = "del_machine")]
pub async fn del_machine(id: i32) -> Result<(), ServerFnError> {
    // Load SQLite
    let db = open_sqlite()?;
    let rsql = db
        .lock()
        .map_err(|_| ServerFnError::new("SQLite Lock Error"))?;
    rsql.execute("DELETE FROM machines WHERE id = ?1", rusqlite::params![id])
        .map_err(ServerFnError::new)?;

    Ok(())
}

//DB Fetch Machine Data for Leptos to Display
#[server(name = GetMachine, prefix = "/api", endpoint = "get_machines")]
pub async fn get_machines() -> Result<Vec<Machine>, ServerFnError> {
    //Load SQLite
    let db = open_sqlite()?;
    let rsql = db
        .lock()
        .map_err(|_| ServerFnError::new("SQLite Lock Error"))?;
    // Fetch Entries
    let mut stmt = rsql
        .prepare("SELECT id, name, ip_address, mac_address FROM machines")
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

#[cfg(feature = "ssr")]
fn open_sqlite() -> Result<std::sync::Arc<std::sync::Mutex<rusqlite::Connection>>, ServerFnError> {
    let rsql = use_context::<std::sync::Arc<std::sync::Mutex<rusqlite::Connection>>>()
        .ok_or_else(|| ServerFnError::new("SQPlite DB Missing from Context"))?;

    Ok(rsql)
}
