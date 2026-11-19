use leptos::prelude::*;
use serde::{Deserialize, Serialize};
#[cfg(feature = "ssr")]
use std::net::{TcpStream, ToSocketAddrs, UdpSocket};
#[cfg(feature = "ssr")]
use std::time::Duration;
use std::time::{SystemTime, UNIX_EPOCH};

// Machine Row
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Machine {
    pub id: i64,
    pub name: String,
    pub ip_address: String,
    pub mac_address: String,
    pub probe_port: i32,
    pub last_state_change: i64,
    pub last_wake: i64,
}

// Machine With Live Probe State
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MachineStatus {
    pub machine: Machine,
    pub up: bool,
}

// Fleet State With The Server's Check Timestamp, So The Ui Never Mixes Clocks
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct FleetStatus {
    pub now: i64,
    pub machines: Vec<MachineStatus>,
}

// Wake On Lan Result
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct WolOutcome {
    pub sent: bool,
    pub note: String,
}

// Unix Seconds Since Epoch
pub fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

// Mac Shape Check, Shared By The Ui And The Server So Both Enforce The Same Rule
pub fn valid_mac(m: &str) -> bool {
    let parts: Vec<&str> = m.split(':').collect();
    parts.len() == 6
        && parts
            .iter()
            .all(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_hexdigit()))
}

// Fetch All Machines
#[server(name = GetMachine, prefix = "/api", endpoint = "get_machines")]
pub async fn get_machines() -> Result<Vec<Machine>, ServerFnError> {
    let db = open_sqlite()?;
    let rsql = db
        .lock()
        .map_err(|_| ServerFnError::new("SQLite Lock Error"))?;
    let mut stmt = rsql
        .prepare(
            "SELECT id, name, ip_address, mac_address, probe_port, last_state_change, last_wake FROM machines",
        )
        .map_err(ServerFnError::new)?;
    let rows = stmt
        .query_map([], |row| {
            Ok(Machine {
                id: row.get(0)?,
                name: row.get(1)?,
                ip_address: row.get(2)?,
                mac_address: row.get(3)?,
                probe_port: row.get(4)?,
                last_state_change: row.get(5)?,
                last_wake: row.get(6)?,
            })
        })
        .map_err(ServerFnError::new)?;
    let mut machines = Vec::new();
    for row in rows {
        machines.push(row.map_err(ServerFnError::new)?);
    }
    Ok(machines)
}

// Insert A Machine, Then Probe It So The First Render Has Real State
#[server(name = NewMachine, prefix = "/api", endpoint = "new_machine")]
pub async fn new_machine(
    name: String,
    ip_address: String,
    mac_address: String,
) -> Result<(), ServerFnError> {
    // The Ui Validates Too, But The Endpoint Is Reachable Without It
    let name = name.trim().to_string();
    let ip_address = ip_address.trim().to_string();
    let mac_address = mac_address.trim().to_lowercase();
    if name.is_empty() {
        return Err(ServerFnError::new("Name Is Required"));
    }
    if ip_address.parse::<std::net::Ipv4Addr>().is_err() {
        return Err(ServerFnError::new("Invalid IPv4 Address"));
    }
    if !valid_mac(&mac_address) {
        return Err(ServerFnError::new("Invalid Mac (use aa:bb:cc:dd:ee:ff)"));
    }
    let db = open_sqlite()?;
    let id = {
        let rsql = db
            .lock()
            .map_err(|_| ServerFnError::new("SQLite Lock Error"))?;
        rsql.execute(
            "INSERT INTO machines (name, ip_address, mac_address) VALUES (?1, ?2, ?3)",
            rusqlite::params![name, ip_address, mac_address],
        )
        .map_err(ServerFnError::new)?;
        rsql.last_insert_rowid()
    };
    // Probe Off The Runtime Thread, And Without Holding The Db Lock
    // 22 Must Match The probe_port Default In main.rs
    let ip = ip_address;
    let mac = mac_address;
    let up = tokio::task::spawn_blocking(move || probe_alive(&ip, 22, &mac))
        .await
        .unwrap_or(false);
    if up {
        let rsql = db
            .lock()
            .map_err(|_| ServerFnError::new("SQLite Lock Error"))?;
        // Backdate So A Machine Found Up Does Not Read As Just Booted
        rsql.execute(
            "UPDATE machines SET last_up = 1, last_state_change = ?2 WHERE id = ?1",
            rusqlite::params![id, now_secs().saturating_sub(30)],
        )
        .map_err(ServerFnError::new)?;
    }
    Ok(())
}

// Delete A Machine
#[server(name = DelMachine, prefix = "/api", endpoint = "del_machine")]
pub async fn del_machine(id: i32) -> Result<(), ServerFnError> {
    let db = open_sqlite()?;
    let rsql = db
        .lock()
        .map_err(|_| ServerFnError::new("SQLite Lock Error"))?;
    rsql.execute("DELETE FROM machines WHERE id = ?1", rusqlite::params![id])
        .map_err(ServerFnError::new)?;
    Ok(())
}

// Send Wake On Lan Magic Packets To A Machine
#[server(name = WolMachine, prefix = "/api", endpoint = "wol_machine")]
pub async fn wol_machine(id: i32) -> Result<WolOutcome, ServerFnError> {
    let db = open_sqlite()?;
    let (name, mac) = {
        let rsql = db
            .lock()
            .map_err(|_| ServerFnError::new("SQLite Lock Error"))?;
        rsql.query_row(
            "SELECT name, mac_address FROM machines WHERE id = ?1",
            rusqlite::params![id],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )
        .map_err(|_| ServerFnError::new("Machine Not Found"))?
    };
    // Mac In The Form aa:bb:cc:dd:ee:ff
    let mac_bytes: [u8; 6] = match mac
        .split(':')
        .map(|h| u8::from_str_radix(h, 16))
        .collect::<Result<Vec<u8>, _>>()
    {
        Ok(v) if v.len() == 6 => v.try_into().unwrap(),
        _ => {
            return Ok(WolOutcome {
                sent: false,
                note: format!("Invalid Mac For {name}"),
            });
        }
    };
    // Magic Packet Is 6xff Followed By The Mac Repeated 16 Times
    let mut packet = [0u8; 6 + 16 * 6];
    packet[..6].copy_from_slice(&[0xff; 6]);
    for slot in packet[6..].chunks_mut(6) {
        slot.copy_from_slice(&mac_bytes);
    }
    let sock = UdpSocket::bind("0.0.0.0:0").map_err(ServerFnError::new)?;
    sock.set_broadcast(true).map_err(ServerFnError::new)?;
    // TODO(train): Burst Count And Interval Are Tuned For Home Nics
    for _ in 0..5 {
        // TODO(train): Limited Broadcast 255.255.255.255 Port 9; Some Switches Want The Subnet Broadcast Instead
        sock.send_to(&packet, "255.255.255.255:9")
            .map_err(ServerFnError::new)?;
        // TODO(train): Multi-Nic - Bind The Socket To The Interface That Routes To The Target Subnet
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let rsql = db
        .lock()
        .map_err(|_| ServerFnError::new("SQLite Lock Error"))?;
    rsql.execute(
        "UPDATE machines SET last_wake = ?2 WHERE id = ?1",
        rusqlite::params![id, now_secs()],
    )
    .map_err(ServerFnError::new)?;
    Ok(WolOutcome {
        sent: true,
        note: format!("Wake Packets Sent To {name}"),
    })
}

// Probe All Machines In Parallel And Track State Changes
#[server(name = CheckMachines, prefix = "/api", endpoint = "check_machines")]
pub async fn check_machines() -> Result<FleetStatus, ServerFnError> {
    let db = open_sqlite()?;
    let (machines, last_ups) = {
        let rsql = db
            .lock()
            .map_err(|_| ServerFnError::new("SQLite Lock Error"))?;
        let mut stmt = rsql
            .prepare(
                "SELECT id, name, ip_address, mac_address, probe_port, last_state_change, last_wake, last_up FROM machines",
            )
            .map_err(ServerFnError::new)?;
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    Machine {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        ip_address: row.get(2)?,
                        mac_address: row.get(3)?,
                        probe_port: row.get(4)?,
                        last_state_change: row.get(5)?,
                        last_wake: row.get(6)?,
                    },
                    row.get::<_, i64>(7)?,
                ))
            })
            .map_err(ServerFnError::new)?;
        let mut ms = Vec::new();
        let mut us = Vec::new();
        for r in rows {
            let (m, u) = r.map_err(ServerFnError::new)?;
            ms.push(m);
            us.push(u);
        }
        (ms, us)
    };
    // Probe Each Machine On Its Own Thread
    let handles: Vec<_> = machines
        .iter()
        .zip(last_ups.iter())
        .map(|(m, last_up)| {
            let (id, ip, mac, port, last_up) = (
                m.id,
                m.ip_address.clone(),
                m.mac_address.clone(),
                m.probe_port,
                *last_up,
            );
            tokio::task::spawn_blocking(move || {
                let up = probe_alive(&ip, port as u16, &mac);
                (id, last_up, up)
            })
        })
        .collect();
    let mut results = Vec::new();
    for h in handles {
        results.push(
            h.await
                .map_err(|_| ServerFnError::new("Probe Task Join Error"))?,
        );
    }
    // Record State Changes And Return Fresh State
    let now = now_secs();
    let rsql = db
        .lock()
        .map_err(|_| ServerFnError::new("SQLite Lock Error"))?;
    let mut status = Vec::new();
    for m in &machines {
        let (last_up, up) = results
            .iter()
            .find(|r| r.0 == m.id)
            .map(|r| (r.1, r.2))
            .unwrap_or((0, false));
        let mut machine = m.clone();
        if up as i64 != last_up {
            rsql.execute(
                "UPDATE machines SET last_up = ?2, last_state_change = ?3 WHERE id = ?1",
                rusqlite::params![m.id, up as i64, now],
            )
            .map_err(ServerFnError::new)?;
            machine.last_state_change = now;
        }
        status.push(MachineStatus { machine, up });
    }
    // Return The Server's Clock So Uptimes Stay Right Even When A Browser's Clock Drifts
    Ok(FleetStatus {
        now,
        machines: status,
    })
}

// Liveness Probe: Ping First, Tcp Fallback, Arp Logged For Diagnostics
// Runs Only While A Browser Polls (check_machines) — There Is No Background Loop
#[cfg(feature = "ssr")]
fn probe_alive(ip: &str, port: u16, want_mac: &str) -> bool {
    let ping = ping_ok(ip);
    // Skip Tcp When Ping Already Proved The Host Up (The Old Binary Logged It As "-")
    let tcp = if ping { None } else { Some(tcp_ok(ip, port)) };
    let up = ping || tcp.unwrap_or(false);
    // Arp Is Diagnostic Only: A Stale Entry Must Not Rescue A Silent Host
    eprintln!(
        "[probe] {} ping={} tcp={} arp=[saw={} want={}] => {}",
        ip,
        if ping { "Y" } else { "N" },
        match tcp {
            Some(true) => "Y",
            Some(false) => "N",
            None => "-",
        },
        arp_mac(ip),
        want_mac,
        if up { "UP" } else { "DOWN" }
    );
    up
}

// Icmp Echo Via System Ping; Two Packets So One Lost Frame Does Not Read As Down
#[cfg(feature = "ssr")]
fn ping_ok(ip: &str) -> bool {
    std::process::Command::new("ping")
        .args(["-c", "2", ip])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

// Tcp Liveness Probe; A Refused Connection Proves The Host Is Up, Only The Port Is Closed
#[cfg(feature = "ssr")]
fn tcp_ok(ip: &str, port: u16) -> bool {
    let addr = match (ip, port).to_socket_addrs().ok().and_then(|mut a| a.next()) {
        Some(a) => a,
        None => return false,
    };
    match TcpStream::connect_timeout(&addr, Duration::from_millis(700)) {
        Ok(_) => true,
        Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => true,
        Err(_) => false,
    }
}

// Mac The Kernel Bound To This Ip (Linux /proc/net/arp); "none" Elsewhere Or Unresolved
#[cfg(feature = "ssr")]
fn arp_mac(ip: &str) -> String {
    std::fs::read_to_string("/proc/net/arp")
        .ok()
        .and_then(|t| {
            t.lines()
                .find(|l| l.split_whitespace().next() == Some(ip))
                .map(|l| l.split_whitespace().nth(3).unwrap_or("none").to_string())
        })
        .unwrap_or_else(|| "none".to_string())
}

// Pull SQLite From Context
#[cfg(feature = "ssr")]
fn open_sqlite() -> Result<std::sync::Arc<std::sync::Mutex<rusqlite::Connection>>, ServerFnError> {
    let rsql = use_context::<std::sync::Arc<std::sync::Mutex<rusqlite::Connection>>>()
        .ok_or_else(|| ServerFnError::new("SQLite DB Missing from Context"))?;
    Ok(rsql)
}
