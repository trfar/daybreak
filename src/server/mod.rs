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
    pub last_wake: i64,
    pub last_up: i64,
}

// TCP Fallback Probe Port. Fixed At 22: Old topology.json Files May Carry A
// `probe_port` Field, Which serde Ignores On Load And Drops On The Next Save.
const PROBE_PORT: u16 = 22;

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

// Server-Side Cache Of The Last Completed Probe Round. check_machines Serves
// It Instantly; A Missing Or Stale Entry Starts A Background Round Instead Of
// Making The Browser Wait On The Slowest Probe (A Down Machine Can Take ~8s
// With Its Retry). Shared Through Context As Arc<Mutex<FleetCache>>.
#[cfg(feature = "ssr")]
#[derive(Default)]
pub struct FleetCache {
    pub status: Option<FleetStatus>,
    pub probing: bool,
}

// A Cached Round Is Served As-Is Until It's This Old. Set Just Under The 10s
// Client Poll So Every Poll Refreshes, While Bursts From Several Tabs Still
// Share One Round Via The probing Flag.
#[cfg(feature = "ssr")]
const CACHE_TTL_SECS: i64 = 8;

#[cfg(feature = "ssr")]
fn status_is_fresh(fs: &FleetStatus, now: i64) -> bool {
    now.saturating_sub(fs.now) < CACHE_TTL_SECS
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
    let topo = open_topo()?;
    let id = {
        let mut machines = topo
            .lock()
            .map_err(|_| ServerFnError::new("Topology Lock Error"))?;
        let id = machines.iter().map(|m| m.id).max().unwrap_or(0) + 1;
        machines.push(Machine {
            id,
            name,
            ip_address: ip_address.clone(),
            mac_address: mac_address.clone(),
            last_wake: 0,
            last_up: 0,
        });
        save_topo(&*machines)?;
        id
    };
    // Probe Off The Runtime Thread, And Without Holding The Topology Lock
    let ip = ip_address;
    let mac = mac_address;
    let (up, diag) = tokio::task::spawn_blocking(move || probe_up(&ip, &mac))
        .await
        .unwrap_or((false, String::new()));
    if up {
        // One Diagnostic Line Per Machine-Add (Not Per Poll)
        eprintln!("[probe] {diag} => UP");
        let mut machines = topo
            .lock()
            .map_err(|_| ServerFnError::new("Topology Lock Error"))?;
        // Backdate So A Machine Found Up Does Not Read As Just Booted
        if let Some(m) = machines.iter_mut().find(|m| m.id == id) {
            m.last_up = 1;
            save_topo(&*machines)?;
        }
    }
    // Upsert Into The Warm Cache So The Immediate Post-Add Refresh (The Ui
    // Calls One) Shows The New Machine Without Waiting For A Full Round. A
    // Missing Cache Is Not An Error: The Next Round Reconciles Anyway.
    if let Ok(cache) = open_cache()
        && let Ok(mut c) = cache.lock()
        && let Ok(machines) = topo.lock()
        && let Some(fs) = &mut c.status
        && let Some(m) = machines.iter().find(|m| m.id == id)
    {
        fs.machines.retain(|ms| ms.machine.id != id);
        fs.machines.push(MachineStatus {
            machine: m.clone(),
            up,
        });
    }
    Ok(())
}

// Delete A Machine
#[server(name = DelMachine, prefix = "/api", endpoint = "del_machine")]
pub async fn del_machine(id: i64) -> Result<(), ServerFnError> {
    let topo = open_topo()?;
    let removed = {
        let mut machines = topo
            .lock()
            .map_err(|_| ServerFnError::new("Topology Lock Error"))?;
        let len = machines.len();
        machines.retain(|m| m.id != id);
        let removed = machines.len() != len;
        if removed {
            save_topo(&*machines)?;
        }
        removed
    };
    // Keep The Warm Cache Consistent So The Next Poll Drops It Immediately.
    // A Missing Cache Is Fine: The Next Round Reconciles Anyway.
    if removed
        && let Ok(cache) = open_cache()
        && let Ok(mut c) = cache.lock()
        && let Some(fs) = &mut c.status
    {
        fs.machines.retain(|ms| ms.machine.id != id);
    }
    Ok(())
}

// Send Wake On Lan Magic Packets To A Machine
#[server(name = WolMachine, prefix = "/api", endpoint = "wol_machine")]
pub async fn wol_machine(id: i64) -> Result<WolOutcome, ServerFnError> {
    let topo = open_topo()?;
    let (name, mac) = {
        let machines = topo
            .lock()
            .map_err(|_| ServerFnError::new("Topology Lock Error"))?;
        let m = machines
            .iter()
            .find(|m| m.id == id)
            .ok_or_else(|| ServerFnError::new("Machine Not Found"))?;
        (m.name.clone(), m.mac_address.clone())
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
    // Five Packets At 100ms: Tuned For Home NICs And Switches That Drop The
    // First Burst On A Cold Wake Path. Sent To The Limited Broadcast Address;
    // Some Switches Want The Subnet-Directed Broadcast Instead, And Multi-NIC
    // Hosts Should Bind The Socket To The Interface That Routes To The Target.
    for _ in 0..5 {
        sock.send_to(&packet, "255.255.255.255:9")
            .map_err(ServerFnError::new)?;
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    {
        let mut machines = topo
            .lock()
            .map_err(|_| ServerFnError::new("Topology Lock Error"))?;
        if let Some(m) = machines.iter_mut().find(|m| m.id == id) {
            m.last_wake = now_secs();
            save_topo(&*machines)?;
        }
    }
    Ok(WolOutcome {
        sent: true,
        note: format!("Wake Packets Sent To {name}"),
    })
}

// Serve The Fleet Status From The Server-Side Cache So No Browser Ever Waits
// On Probes. A Missing Or Stale Entry Starts One Deduplicated Background
// Round; The 10s Client Poll Picks The Fresh Result Up On Its Next Tick.
#[server(name = CheckMachines, prefix = "/api", endpoint = "check_machines")]
pub async fn check_machines() -> Result<FleetStatus, ServerFnError> {
    let topo = open_topo()?;
    let cache = open_cache()?;
    {
        let c = cache
            .lock()
            .map_err(|_| ServerFnError::new("Fleet Cache Lock Error"))?;
        if let Some(fs) = &c.status
            && status_is_fresh(fs, now_secs())
        {
            return Ok(fs.clone());
        }
    }
    spawn_probe_round(topo, cache.clone());
    let c = cache
        .lock()
        .map_err(|_| ServerFnError::new("Fleet Cache Lock Error"))?;
    // Cold Cache (Just Booted, Round Still Running): The Empty Fleet Clears
    // On Its Own Once The Round Lands, One Poll Cycle Later At The Latest.
    Ok(c.status.clone().unwrap_or(FleetStatus {
        now: now_secs(),
        machines: Vec::new(),
    }))
}

// One Full Probe Round: Ping/Tcp/Arp Every Machine In Parallel, Record
// Flips, Persist The Topology Only When Something Actually Changed. Runs On
// A Background Task; Its Result Lands In The Fleet Cache.
#[cfg(feature = "ssr")]
async fn run_probe_round(
    topo: std::sync::Arc<std::sync::Mutex<Vec<Machine>>>,
) -> Result<FleetStatus, ServerFnError> {
    let machines = topo
        .lock()
        .map_err(|_| ServerFnError::new("Topology Lock Error"))?
        .clone();
    // Probe Each Machine On Its Own Thread
    let handles: Vec<_> = machines
        .iter()
        .map(|m| {
            let (id, ip, mac, last_up) = (
                m.id,
                m.ip_address.clone(),
                m.mac_address.clone(),
                m.last_up,
            );
            tokio::task::spawn_blocking(move || {
                let (up, diag) = probe_up(&ip, &mac);
                (id, last_up, up, diag)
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
    // Record State Changes And Build The Round's Result
    let now = now_secs();
    let mut status = Vec::new();
    {
        let mut machines = topo
            .lock()
            .map_err(|_| ServerFnError::new("Topology Lock Error"))?;
        let mut changed = false;
        for m in machines.iter_mut() {
            let (up, diag) = results
                .iter()
                .find(|r| r.0 == m.id)
                .map(|r| (r.2, r.3.as_str()))
                .unwrap_or((false, ""));
            if up as i64 != m.last_up {
                m.last_up = up as i64;
                changed = true;
                // Log Only On State Flips; A 10s Poll Must Not Flood The Journal
                eprintln!(
                    "[probe] {diag} => {}",
                    if up { "UP" } else { "DOWN" }
                );
            }
            status.push(MachineStatus { machine: m.clone(), up });
        }
        // Only Touch The File When A Machine Actually Flipped State
        if changed {
            save_topo(&*machines)?;
        }
    }
    // Return The Server's Clock So Uptimes Stay Right Even When A Browser's Clock Drifts
    Ok(FleetStatus { now, machines: status })
}

// Start One Probe Round If None Is Already Running; Returns At Once And
// Lands The Result In The Cache When The Round Finishes (~1-8s). A Failed
// Round Keeps The Previous Status And Clears The Guard So The Next Poll
// Retries.
#[cfg(feature = "ssr")]
pub fn spawn_probe_round(
    topo: std::sync::Arc<std::sync::Mutex<Vec<Machine>>>,
    cache: std::sync::Arc<std::sync::Mutex<FleetCache>>,
) {
    {
        // Claim The Guard Before Spawning So Concurrent Polls Share One Round
        let mut c = match cache.lock() {
            Ok(c) => c,
            Err(_) => return,
        };
        if c.probing {
            return;
        }
        c.probing = true;
    }
    tokio::spawn(async move {
        let round = run_probe_round(topo).await;
        if let Ok(mut c) = cache.lock() {
            if let Ok(fs) = round {
                c.status = Some(fs);
            }
            c.probing = false;
        }
    });
}

// Liveness Probe: Ping First, Tcp Fallback, Arp Diagnostics Returned To The Caller
// Runs Inside Probe Rounds Started By spawn_probe_round (Boot Warmup And
// Stale Polls From check_machines)
#[cfg(feature = "ssr")]
fn probe_alive(ip: &str, want_mac: &str) -> (bool, String) {
    let ping = ping_ok(ip);
    // Skip Tcp When Ping Already Proved The Host Up (The Old Binary Logged It As "-")
    let tcp = if ping { None } else { Some(tcp_ok(ip, PROBE_PORT)) };
    let up = ping || tcp.unwrap_or(false);
    // Arp Is Diagnostic Only: A Stale Entry Must Not Rescue A Silent Host
    let diag = format!(
        "{} ping={} tcp={} arp=[saw={} want{}]",
        ip,
        if ping { "Y" } else { "N" },
        match tcp {
            Some(true) => "Y",
            Some(false) => "N",
            None => "-",
        },
        arp_mac(ip),
        want_mac
    );
    (up, diag)
}

// Probe With One Retry: A Cold Tailscale/WireGuard Path Drops The First Bursts,
// And A Single Miss On A 10s Poll Would Show A Booted Machine As Down For ~15s
#[cfg(feature = "ssr")]
fn probe_up(ip: &str, mac: &str) -> (bool, String) {
    let (up, diag) = probe_alive(ip, mac);
    if up {
        return (up, diag);
    }
    std::thread::sleep(Duration::from_secs(1));
    probe_alive(ip, mac)
}

// Icmp Echo Via System Ping. Three Quick Packets With A 1s Reply Deadline:
// Without -W, Iputils Waits ~11s After The Last Packet When Nothing Replies,
// Which Stalls Every Failed Check Far Longer Than The 10s Ui Poll
#[cfg(feature = "ssr")]
fn ping_ok(ip: &str) -> bool {
    std::process::Command::new("ping")
        .args(["-c", "3", "-W", "1", "-i", "0.25", ip])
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

// Topology File Next To The Binary; Plain Json, 0600, Atomic Write (temp + rename)
#[cfg(feature = "ssr")]
const TOPO_FILE: &str = "topology.json";

#[cfg(feature = "ssr")]
pub fn load_topo() -> Vec<Machine> {
    match std::fs::read_to_string(TOPO_FILE) {
        // Fresh Install: No File Yet
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        // An Empty File Is Treated As Fresh Too, So A Cleared File Does Not Panic The Server
        Ok(s) if s.trim().is_empty() => Vec::new(),
        // Writes Are Atomic (rename), So A Bad File Means Manual Editing Gone Wrong
        Ok(s) => serde_json::from_str(&s)
            .unwrap_or_else(|e| panic!("Failed to parse {TOPO_FILE}: {e}")),
        Err(e) => panic!("Failed to read {TOPO_FILE}: {e}"),
    }
}

#[cfg(feature = "ssr")]
fn save_topo(machines: &[Machine]) -> Result<(), ServerFnError> {
    let json = serde_json::to_string_pretty(machines).map_err(ServerFnError::new)?;
    let tmp = format!("{TOPO_FILE}.tmp");
    std::fs::write(&tmp, json).map_err(ServerFnError::new)?;
    #[cfg(unix)]
    std::fs::set_permissions(&tmp, std::os::unix::fs::PermissionsExt::from_mode(0o600))
        .map_err(ServerFnError::new)?;
    std::fs::rename(&tmp, TOPO_FILE).map_err(ServerFnError::new)?;
    Ok(())
}

// Pull Topology From Context
#[cfg(feature = "ssr")]
fn open_topo() -> Result<std::sync::Arc<std::sync::Mutex<Vec<Machine>>>, ServerFnError> {
    let topo = use_context::<std::sync::Arc<std::sync::Mutex<Vec<Machine>>>>()
        .ok_or_else(|| ServerFnError::new("Topology Missing from Context"))?;
    Ok(topo)
}

// Pull Fleet Cache From Context
#[cfg(feature = "ssr")]
fn open_cache() -> Result<std::sync::Arc<std::sync::Mutex<FleetCache>>, ServerFnError> {
    let cache = use_context::<std::sync::Arc<std::sync::Mutex<FleetCache>>>()
        .ok_or_else(|| ServerFnError::new("Fleet Cache Missing from Context"))?;
    Ok(cache)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topology_round_trip() {
        let m = Machine {
            id: 2,
            name: "King-Linux".into(),
            ip_address: "100.95.84.75".into(),
            mac_address: "aa:bb:cc:dd:ee:ff".into(),
            last_wake: 0,
            last_up: 1,
        };
        let s = serde_json::to_string(&[m.clone()]).unwrap();
        let v: Vec<Machine> = serde_json::from_str(&s).unwrap();
        assert_eq!(v, vec![m]);
    }

    // Old Files Carry A probe_port Field (And May Lack None); serde Must Ignore
    // Unknown Fields So An Upgrade Never Bricks An Existing topology.json
    #[test]
    fn legacy_topology_still_loads() {
        let s = r#"[{"id":1,"name":"old","ip_address":"192.168.1.5","mac_address":"aa:bb:cc:dd:ee:ff","probe_port":22,"last_wake":0,"last_up":0}]"#;
        let v: Vec<Machine> = serde_json::from_str(s).unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].name, "old");
    }

    #[test]
    fn mac_validation_edges() {
        assert!(valid_mac("aa:bb:cc:dd:ee:ff"));
        assert!(valid_mac("AA:BB:CC:DD:EE:FF"));
        assert!(!valid_mac(""));
        assert!(!valid_mac("aa:bb:cc:dd:ee")); // 5 groups
        assert!(!valid_mac("aa:bb:cc:dd:ee:ff:00")); // 7 groups
        assert!(!valid_mac("a:bb:cc:dd:ee:ff")); // 1-char group
        assert!(!valid_mac("aa:bb:cc:dd:ee:gg")); // non-hex
        assert!(!valid_mac("aa-bb-cc-dd-ee-ff")); // wrong separator
    }

    // The Cache Window Keeps The 10s Poll Refreshing Every Round While Letting
    // A Second Tab's Burst Share The Same Round
    #[test]
    fn cache_freshness_window() {
        let fs = FleetStatus {
            now: 100,
            machines: vec![],
        };
        assert!(status_is_fresh(&fs, 107));
        assert!(!status_is_fresh(&fs, 108));
        assert!(status_is_fresh(&fs, 50)); // A Skewed Clock Still Counts As Fresh
    }
}
