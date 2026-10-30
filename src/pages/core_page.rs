use leptos::prelude::*;
use leptos::task::spawn;
use std::net::IpAddr;
#[cfg(feature = "hydrate")]
use std::time::Duration;

use crate::pages::ui::{fmt_age, fmt_duration, later, pill_state, Toast, valid_mac};
use crate::server::{check_machines, new_machine, now_secs, wol_machine, MachineStatus};

// Fleet Page - Detailed Machine Cards Plus Machine Setup
#[component]
pub fn CorePage() -> impl IntoView {
    let (machines, set_machines) = signal(Vec::<MachineStatus>::new());
    let (checked_at, set_checked_at) = signal(0_i64);
    let (wake_id, set_wake_id) = signal(None::<i64>);
    let (toast, set_toast) = signal(None::<(String, bool)>);
    let (name, set_name) = signal(String::new());
    let (ip, set_ip) = signal(String::new());
    let (mac, set_mac) = signal(String::new());
    let (errs, set_errs) = signal((String::new(), String::new(), String::new()));
    let (busy, set_busy) = signal(false);
    #[cfg(not(feature = "hydrate"))]
    let _ = (set_machines, set_checked_at);

    // Initial Fetch And 10 Second Polling (Client Only)
    #[cfg(feature = "hydrate")]
    {
        let (m, c) = (set_machines, set_checked_at);
        refresh(m, c);
        let (m2, c2) = (set_machines, set_checked_at);
        set_interval(move || refresh(m2, c2), Duration::from_secs(10));
    }

    let add = move || {
        let n = name.get().trim().to_string();
        let i = ip.get().trim().to_string();
        let mc = mac.get().trim().to_lowercase();
        let (en, ei, em) = if n.is_empty() {
            (String::from("Required"), String::new(), String::new())
        } else if i.parse::<IpAddr>().is_err() {
            (String::new(), String::from("Invalid Ip"), String::new())
        } else if !valid_mac(&mc) {
            (String::new(), String::new(), String::from("Use aa:bb:cc:dd:ee:ff"))
        } else {
            (String::new(), String::new(), String::new())
        };
        let clean = en.is_empty() && ei.is_empty() && em.is_empty();
        set_errs.set((en, ei, em));
        if clean {
            set_name.set(String::new());
            set_ip.set(String::new());
            set_mac.set(String::new());
            set_busy.set(true);
            let (n2, i2, mc2) = (n, i, mc);
            let (m, c, t, b) = (set_machines, set_checked_at, set_toast, set_busy);
            spawn(async move {
                let err = match new_machine(n2, i2, mc2).await {
                    Ok(()) => {
                        t.set(Some((String::from("Machine Added"), false)));
                        // New Machine Is Probed Server-Side; Pull Its Real State Now
                        refresh(m, c);
                        None
                    }
                    Err(e) => Some(format!("Add Failed {e}")),
                };
                if let Some(e) = err {
                    t.set(Some((e, true)));
                }
                b.set(false);
                later(4_000, move || t.set(None));
            });
        }
    };

    let wake = Callback::new(move |id: i64| {
        set_wake_id.set(Some(id));
        let (w, t) = (set_wake_id, set_toast);
        spawn(async move {
            let (note, err) = match wol_machine(id as i32).await {
                Ok(o) => (o.note, !o.sent),
                Err(e) => (format!("Wake Failed {e}"), true),
            };
            w.set(None);
            t.set(Some((note, err)));
            later(4_000, move || t.set(None));
        });
    });

    let list = machines;
    let wake_sig = wake_id;
    let checked = checked_at;

    view! {
        <div class="page-head">
            <div class="head-left">
                <span class="page-title">"FLEET"</span>
                <span class="page-sub">
                    {move || {
                        let ms = list.get();
                        let up = ms.iter().filter(|m| m.up).count();
                        format!("{up}/{} Online", ms.len())
                    }}
                </span>
            </div>
            <span class="head-note">
                {move || {
                    let t = checked.get();
                    if t == 0 {
                        String::from("Waiting For First Check")
                    } else {
                        format!("Updated {}", fmt_age(now_secs() - t))
                    }
                }}
            </span>
        </div>
        <div class="add-card">
            <h3>"Register Machine"</h3>
            <form
                class="form-grid"
                on:submit=move |ev| {
                    ev.prevent_default();
                    add();
                }
            >
                <div class="field">
                    <label for="m-name">"Name"</label>
                    <input
                        id="m-name"
                        placeholder="gpu-box"
                        value=move || name.get()
                        on:input=move |ev| set_name.set(event_target_value(&ev))
                    />
                    <Show when=move || !errs.get().0.is_empty()>
                        <span class="field-err">{move || errs.get().0.clone()}</span>
                    </Show>
                </div>
                <div class="field">
                    <label for="m-ip">"Ip"</label>
                    <input
                        id="m-ip"
                        placeholder="192.168.1.10"
                        value=move || ip.get()
                        on:input=move |ev| set_ip.set(event_target_value(&ev))
                    />
                    <Show when=move || !errs.get().1.is_empty()>
                        <span class="field-err">{move || errs.get().1.clone()}</span>
                    </Show>
                </div>
                <div class="field">
                    <label for="m-mac">"Mac"</label>
                    <input
                        id="m-mac"
                        placeholder="aa:bb:cc:dd:ee:ff"
                        value=move || mac.get()
                        on:input=move |ev| set_mac.set(event_target_value(&ev))
                    />
                    <Show when=move || !errs.get().2.is_empty()>
                        <span class="field-err">{move || errs.get().2.clone()}</span>
                    </Show>
                </div>
                <button class="btn btn-primary" type="submit" disabled=move || busy.get()>
                    {move || if busy.get() { "Adding…" } else { "Add" }}
                </button>
            </form>
        </div>
        <Show when=move || !list.get().is_empty() fallback=move || view! {
            <div class="empty">
                <p class="empty-title">"No Machines Yet"</p>
                <p>"Register Your First Machine Above To Start The Fleet"</p>
            </div>
        }>
            <div class="card-grid">
                {move || {
                    let wake_now = wake_sig.get();
                    let checked_now = checked.get();
                    list.get().into_iter().map(|ms| {
                        let id = ms.machine.id;
                        let on_wake = Callback::new({
                            let w = wake.clone();
                            move |_| w.run(id)
                        });
                        view! {
                            <MachineCard ms=ms waking=wake_now == Some(id) checked=checked_now on_wake=on_wake/>
                        }
                    }).collect::<Vec<_>>()
                }}
            </div>
        </Show>
        <Toast toast=toast/>
    }
}

// Fetch Fleet State From The Server
fn refresh(m: WriteSignal<Vec<MachineStatus>>, c: WriteSignal<i64>) {
    spawn(async move {
        if let Ok(status) = check_machines().await {
            m.set(status);
            c.set(now_secs());
        }
    });
}

// Detailed Machine Card
#[component]
fn MachineCard(ms: MachineStatus, waking: bool, checked: i64, on_wake: Callback<()>) -> impl IntoView {
    let up = ms.up;
    let (pill_cls, pill_txt) = pill_state(&ms, checked);
    let name = ms.machine.name;
    let ip = ms.machine.ip_address;
    let mac = ms.machine.mac_address;
    let last_change = ms.machine.last_state_change;
    let last_wake = ms.machine.last_wake;
    let pill_class = format!("pill {pill_cls}");
    let wake_label = if waking { "Waking…" } else if up { "Online" } else { "Wake" };
    let state_txt = if up {
        format!("Up For {}", fmt_duration(checked.saturating_sub(last_change)))
    } else if last_change > 0 {
        format!("Down Since {}", fmt_age(checked.saturating_sub(last_change)))
    } else {
        String::from("Unknown")
    };

    view! {
        <div class="machine-card">
            <div class="card-top">
                <span class="machine-name">{name}</span>
                <span class=pill_class>
                    <span class="dot"/>
                    {pill_txt}
                </span>
            </div>
            <div class="data-rows">
                <div class="data-row">
                    <span class="data-key">"IP"</span>
                    <span class="data-val hot">{ip}</span>
                </div>
                <div class="data-row">
                    <span class="data-key">"MAC"</span>
                    <span class="data-val">{mac}</span>
                </div>
                <div class="data-row">
                    <span class="data-key">"STATE"</span>
                    <span class="data-val">{state_txt}</span>
                </div>
                <Show when=move || { last_wake > 0 }>
                    <div class="data-row">
                        <span class="data-key">"WAKE"</span>
                        <span class="data-val">
                            {format!("Last Wake {}", fmt_age(checked.saturating_sub(last_wake)))}
                        </span>
                    </div>
                </Show>
            </div>
            <button class="wake-btn" disabled=waking || up on:click=move |_| on_wake.run(())>
                {wake_label}
            </button>
        </div>
    }
}
