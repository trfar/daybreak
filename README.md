# Daybreak

A self-hosted Wake-on-LAN dashboard in a single Rust binary. Leptos web UI on top of Axum. Machine Data stored in a SQLCipher-encrypted SQLite DB.

## Why it exists

For machines that run services but shouldn't be left on 24/7 (an AI server or a gaming PC running Sunshine for video game streaming). With Daybreak: open the UI, hit **Wake**, the machine comes back via wifi WoL packets. Reach it from anywhere by running daybreak on your home server and exposing that server on **Tailscale**.

**NOTE:** Your target machine and host machine must be on the same LAN. This is a limitation of WoL itself.

## Requirements

- Target machines: **WoL enabled in BIOS/UEFI** (usually under Power Management), Fast Boot disabled, NIC kept powered while the machine is off/asleep. Note each machine's **MAC address**.
- Build tools: Rust, `rustup target add wasm32-unknown-unknown`, `cargo install cargo-leptos`, a C toolchain (SQLCipher builds from source).

## Install

```sh
git clone <repo-url> ~/projects/daybreak
cd ~/projects/daybreak
cargo leptos build --release
```

Configure: copy `.env.example` to `.env` and set:

- `LEPTOS_SITE_ADDR` — bind address (use `0.0.0.0` for all networks, but I would reccomend binding to your tailscale ip)
- `DB_PASSPHRASE` — encryption key for `topology.db`

Run it, then verify it's alive:

```sh
curl -s -o /dev/null -w "%{http_code}\n" http://127.0.0.1:1031   # expect 200
```

## Keep it on

Run it under a service manager so it starts at boot and restarts on crash.

Linux - `/etc/systemd/system/daybreak.service`:

```ini
[Unit]
Description=Daybreak WoL dashboard
After=network-online.target

[Service]
WorkingDirectory=/opt/daybreak
EnvironmentFile=/opt/daybreak/.env
ExecStart=/opt/daybreak/target/release/daybreak
Restart=always
RestartSec=3

[Install]
WantedBy=multi-user.target
```

```sh
systemctl enable --now daybreak
```

macOS - a LaunchDaemon (or LaunchAgent) plist in `~/Library/LaunchAgents/` with `KeepAlive` set to `true` and the binary path in `ProgramArguments`, then:

```sh
launchctl load ~/Library/LaunchAgents/com.yourname.daybreak.plist
```

## Using it

- **Fleet** - live status (UP / DOWN / BOOTING, probed every 10s), uptime, last wake, and the wake button. Register machines here (name, IP, MAC).
- **Machines** - simplified list with wake and delete. (for family members or partners)

Status is a TCP connect probe to port 22 (refused connection = machine is up). Wake sends a 5-packet UDP magic burst to the broadcast address.
