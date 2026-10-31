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
        let (note, err) = match wol_machine(id as i32).await {
            Ok(o) => (o.note, !o.sent),
            Err(e) => (format!("Wake Failed {e}"), true),
        };
        set_wake_id.set(None);
        set_toast.set(Some((note, err)));
        later(4_000, move || set_toast.set(None));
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

// Wake Button Label Shared By Both Pages
pub fn wake_label(waking: bool, up: bool) -> &'static str {
    if waking {
        "Waking…"
    } else if up {
        "Online"
    } else {
        "Wake"
    }
}

// Card Head Shared By Both Pages: Name Plus Status Pill
#[component]
pub fn MachineHead(ms: MachineStatus, checked: i64) -> impl IntoView {
    let (pill_cls, pill_txt) = pill_state(&ms, checked);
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

// Ip And Mac Rows Shared By Both Pages
#[component]
pub fn MachineRows(ms: MachineStatus) -> impl IntoView {
    view! {
        <div class="data-row">
            <span class="data-key">"IP"</span>
            <span class="data-val hot">{ms.machine.ip_address}</span>
        </div>
        <div class="data-row">
            <span class="data-key">"MAC"</span>
            <span class="data-val">{ms.machine.mac_address}</span>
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
