use leptos::prelude::*;
use leptos::task::spawn;

use crate::server::{check_machines, wol_machine, MachineStatus};

// Fetch Fleet State Into The Shared Signals
pub fn refresh(m: WriteSignal<Vec<MachineStatus>>, c: WriteSignal<i64>) {
    spawn(async move {
        if let Ok(status) = check_machines().await {
            m.set(status.machines);
            // Server Clock, Not This Browser's, So Uptimes Survive A Drifted Laptop
            c.set(status.now);
        }
    });
}

// Shared Wake Handler: Call The Server Fn, Show A Toast, Clear It After 4s
pub fn wake_machine(id: i64, set_wake_id: WriteSignal<Option<i64>>, set_toast: WriteSignal<Option<(String, bool)>>) {
    set_wake_id.set(Some(id));
    spawn(async move {
        let (note, err) = match wol_machine(id).await {
            Ok(o) => (o.note, !o.sent),
            Err(e) => (format!("Wake Failed {e}"), true),
        };
        set_wake_id.set(None);
        set_toast.set(Some((note, err)));
        later(4_000, move || set_toast.set(None));
    });
}

// Shared Status Pill State (css class, label)
pub fn pill_state(ms: &MachineStatus) -> (&'static str, &'static str) {
    if ms.up {
        ("up", "UP")
    } else {
        ("down", "DOWN")
    }
}

// Wake Button Label Shared By Both Pages: Always Wakeable, Even When Up
pub fn wake_label(waking: bool) -> &'static str {
    if waking {
        "Waking…"
    } else {
        "Wake"
    }
}

// Card Head Shared By Both Pages: Name Plus Status Pill
#[component]
pub fn MachineHead(ms: MachineStatus) -> impl IntoView {
    let (pill_cls, pill_txt) = pill_state(&ms);
    let pill_class = format!("pill {pill_cls}");
    view! {
        <div class="card-top">
            <span class="machine-name">{ms.machine.name}</span>
            <span class=pill_class>
                <span class="dot"/>
                {pill_txt}
            </span>
        </div>
    }
}

// Screenshots Are Shared Publicly, So The Display Masks The Subnet And Mac.
// Only The Last IPv4 Octet Is Shown; Real Values Stay In topology.json
// And Are Still Used Server-Side For Probing And WoL.
pub fn mask_ip(ip: &str) -> String {
    let octets: Vec<&str> = ip.split('.').collect();
    if octets.len() == 4 {
        // Bullets, Not Asterisks: The Mono Font Draws * High Like A Superscript,
        // Which Reads As Misaligned Next To The Baseline Dots And Digits
        format!("•••.•••.•••.{}", octets[3])
    } else {
        ip.to_string()
    }
}

pub fn mask_mac(mac: &str) -> String {
    let groups: Vec<&str> = mac.split(':').collect();
    if groups.len() == 6 {
        String::from("••:••:••:••:••:••")
    } else {
        mac.to_string()
    }
}

// Ip And Mac Rows Shared By Both Pages (Masked For Screenshots)
#[component]
pub fn MachineRows(ms: MachineStatus) -> impl IntoView {
    let ip = mask_ip(&ms.machine.ip_address);
    let mac = mask_mac(&ms.machine.mac_address);
    view! {
        <div class="data-row">
            <span class="data-key">"IP"</span>
            <span class="data-val hot">{ip}</span>
        </div>
        <div class="data-row">
            <span class="data-key">"MAC"</span>
            <span class="data-val">{mac}</span>
        </div>
    }
}

// Time Formatting Helpers
pub fn fmt_age(secs: i64) -> String {
    if secs <= 0 {
        return String::from("Now");
    }
    if secs >= 86400 {
        return format!("{}d ago", secs / 86400);
    }
    if secs >= 3600 {
        return format!("{}h ago", secs / 3600);
    }
    if secs >= 60 {
        return format!("{}m ago", secs / 60);
    }
    format!("{secs}s ago")
}

// Run A Closure After A Delay (Client Only)
pub fn later(ms: u64, f: impl FnOnce() + 'static) {
    #[cfg(feature = "hydrate")]
    set_timeout(f, std::time::Duration::from_millis(ms));
    #[cfg(not(feature = "hydrate"))]
    let _ = (ms, f);
}

// Toast Notification
#[component]
pub fn Toast(toast: ReadSignal<Option<(String, bool)>>) -> impl IntoView {
    view! {
        <Show when=move || toast.get().is_some()>
            {move || {
                let (msg, err) = toast.get().unwrap();
                let cls = if err { "toast error" } else { "toast" };
                view! { <div class=cls>{msg}</div> }
            }}
        </Show>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_hide_subnet_and_mac() {
        assert_eq!(mask_ip("192.168.1.10"), "•••.•••.•••.10");
        assert_eq!(mask_ip("100.95.84.75"), "•••.•••.•••.75");
        assert_eq!(mask_ip("not-an-ip"), "not-an-ip");
        assert_eq!(mask_mac("aa:bb:cc:dd:ee:ff"), "••:••:••:••:••:••");
        assert_eq!(mask_mac("zz"), "zz");
    }

    #[test]
    fn age_boundaries() {
        assert_eq!(fmt_age(0), "Now");
        assert_eq!(fmt_age(-5), "Now"); // Clock skew must not render negative ages
        assert_eq!(fmt_age(1), "1s ago");
        assert_eq!(fmt_age(59), "59s ago");
        assert_eq!(fmt_age(60), "1m ago");
        assert_eq!(fmt_age(3599), "59m ago");
        assert_eq!(fmt_age(3600), "1h ago");
        assert_eq!(fmt_age(86399), "23h ago");
        assert_eq!(fmt_age(86400), "1d ago");
        assert_eq!(fmt_age(172800), "2d ago");
    }
}
