# Daybreak

For home labs that run power intesive services (an AI server or a gaming PC running Sunshine). 

With Daybreak: open the UI, hit **Wake**, the machine wakes via a standard WoL magic packet on the LAN. Reach it from anywhere by running daybreak on your home server and exposing that server on **Tailscale**.

**NOTE:** Your target machine and host machine must be on the same LAN. This is a limitation of WoL itself.

## Requirements

- Target machines: **WoL enabled in BIOS/UEFI** (usually under Power Management), Fast Boot disabled, NIC kept powered while the machine is off/asleep. Note each machine's **MAC address**.
- Host machine: `ping` on PATH (status checks use the system `ping`; on minimal Linux images install `iputils`).

## Using Docker

```yaml
services:
  daybreak:
    image: ghcr.io/trfar/daybreak:latest
    container_name: daybreak
    environment:
      - LEPTOS_SITE_ADDR=0.0.0.0:8080
    ports:
      - "1032:8080"
    volumes:
      - /opt/stacks/daybreak:/data
    restart: unless-stopped
```

## Building from Source

- Build tools: Rust 1.85+, `rustup target add wasm32-unknown-unknown`, `cargo install cargo-leptos`.

```sh:
git clone <repo-url> ~/projects/daybreak
cd ~/projects/daybreak
cargo leptos build --release
cp .env.example .env
```

Modify `.env` and set:

- `LEPTOS_SITE_ADDR` — bind address. The default `127.0.0.1:8080` keeps the dashboard local. To reach it from other devices, bind to your Tailscale IP (recommended) — the API has no authentication, so `0.0.0.0` would expose it to everyone on the LAN.

Run the binary, then verify it's alive:

```sh
target/release/daybreak &
curl -s -o /dev/null -w "%{http_code}\n" http://127.0.0.1:8080   # expect 200
```


