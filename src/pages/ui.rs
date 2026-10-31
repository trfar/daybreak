use leptos::prelude::*;
use leptos::task::spawn;

use crate::server::{check_machines, now_secs, MachineStatus};

// Fetch Fleet State Into The Shared Signals
pub fn refresh(m: WriteSignal<Vec<MachineStatus>>, c: WriteSignal<i64>) {
    spawn(async move {
        if let Ok(status) = check_machines().await {
            m.set(status);
            c.set(now_secs());
        }
    });
}

// Shared Status Pill State (css class, label)
pub fn pill_state(ms: &MachineStatus, checked: i64) -> (&'static str, &'static str) {
    let booting = ms.up
        && ms.machine.last_state_change > 0
        && checked > 0
        && checked - ms.machine.last_state_change < 30;
    if booting {
        ("booting", "BOOTING")
    } else if ms.up {
        ("up", "UP")
    } else {
        ("down", "DOWN")
    }
}

// Mac Address Shape Check
pub fn valid_mac(m: &str) -> bool {
    let parts: Vec<&str> = m.split(':').collect();
    parts.len() == 6
        && parts
            .iter()
            .all(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_hexdigit()))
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

pub fn fmt_duration(secs: i64) -> String {
    if secs <= 0 {
        return String::from("Now");
    }
    if secs >= 86400 {
        return format!("{}d {}h", secs / 86400, (secs % 86400) / 3600);
    }
    if secs >= 3600 {
        return format!("{}h {}m", secs / 3600, (secs % 3600) / 60);
    }
    if secs >= 60 {
        return format!("{}m {}s", secs / 60, secs % 60);
    }
    format!("{secs}s")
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
