# Daybreak

A self-hosted Wake-on-LAN dashboard in a single Rust binary (which serves its built site assets from `target/site/`). Leptos web UI on top of Axum. Machine data stored in a local `topology.json` file (mode 0600).

## Why it exists

For machines that run services that shouldn't be left on 24/7 (an AI server or a gaming PC running Sunshine). With Daybreak: open the UI, hit **Wake**, the machine wakes via a standard WoL magic packet on the LAN. Reach it from anywhere by running daybreak on your home server and exposing that server on **Tailscale**.

**NOTE:** Your target machine and host machine must be on the same LAN. This is a limitation of WoL itself.

## Requirements

- Target machines: **WoL enabled in BIOS/UEFI** (usually under Power Management), Fast Boot disabled, NIC kept powered while the machine is off/asleep. Note each machine's **MAC address**.
- Host machine: `ping` on PATH (status checks use the system `ping`; on minimal Linux images install `iputils`).

## Building from Source

- Build tools: Rust 1.85+, `rustup target add wasm32-unknown-unknown`, `cargo install cargo-leptos`.

```sh
git clone <repo-url> ~/projects/daybreak
cd ~/projects/daybreak
cargo leptos build --release
cp .env.example .env
```

Modify `.env` and set:

- `LEPTOS_SITE_ADDR` — bind address (use `0.0.0.0` for all networks, but I would recommend binding to your tailscale ip)

Run the binary, then verify it's alive:

```sh
target/release/daybreak &
curl -s -o /dev/null -w "%{http_code}\n" http://127.0.0.1:8080   # expect 200
```

## Keep it on

Run it under a service manager so it starts at boot and restarts on crash.

The service runs the build in place at `/opt/daybreak` (the binary, the `target/site/` assets and `topology.json` all resolve relative to it) — copy the project there first:

```sh
cp -r ~/projects/daybreak /opt/daybreak
```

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

macOS - a LaunchAgent plist in `~/Library/LaunchAgents/` with `KeepAlive` set to `true` and the binary path in `ProgramArguments`, then:

```sh
launchctl load ~/Library/LaunchAgents/com.yourname.daybreak.plist
```

## Using it

- **Fleet** - live status (UP / DOWN, probed every 10s while the UI is open), last wake, and a wake button that works even when the machine already shows as UP. Register machines here (name, IP, MAC).
- **Machines** - simplified list with wake and delete. (for family members or partners)

Status is a ping (ICMP) from the host, with a TCP port 22 probe as fallback for machines that block ping (refused connection = machine is up). Each probe logs to the journal which MAC actually answered (`arp=[saw=… want=…]`), so a router or duplicate-IP device answering for a sleeping box is easy to spot. Wake sends a 5-packet UDP magic burst to the broadcast address.

The UI masks addresses for screenshots: IPs show only the last octet (`***.***.***.#`) and MACs are fully hidden. Real values live in `topology.json` and are what probing/WoL use.
