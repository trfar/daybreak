use leptos::prelude::*;
use leptos::task::spawn;
#[cfg(feature = "hydrate")]
use std::time::Duration;

use crate::pages::ui::{fmt_age, later, pill_state, Toast};
use crate::server::{check_machines, del_machine, now_secs, wol_machine, MachineStatus};

// Machines Page - Compact Cards With Wake And Delete
#[component]
pub fn SettingsPage() -> impl IntoView {
    let (machines, set_machines) = signal(Vec::<MachineStatus>::new());
    let (checked_at, set_checked_at) = signal(0_i64);
    let (wake_id, set_wake_id) = signal(None::<i64>);
    let (confirm_id, set_confirm_id) = signal(None::<i64>);
    let (toast, set_toast) = signal(None::<(String, bool)>);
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

    let del = move |id: i64| move |_| {
        if confirm_id.get() == Some(id) {
            set_confirm_id.set(None);
            let (m, c, t) = (set_machines, set_checked_at, set_toast);
            spawn(async move {
                let ok = matches!(del_machine(id as i32).await, Ok(()));
                t.set(Some(if ok {
                    (String::from("Machine Removed"), false)
                } else {
                    (String::from("Delete Failed"), true)
                }));
                if ok {
                    refresh(m, c);
                }
                later(4_000, move || t.set(None));
            });
        } else {
            set_confirm_id.set(Some(id));
            let (c, sc) = (confirm_id, set_confirm_id);
            later(3_000, move || {
                if c.get() == Some(id) {
                    sc.set(None);
                }
            });
        }
    };

    let list = machines;
    let wake_sig = wake_id;
    let confirm = confirm_id;
    let checked = checked_at;

    view! {
        <div class="page-head">
            <div class="head-left">
                <span class="page-title">"MACHINES"</span>
                <span class="page-sub">
                    {move || format!("{} Registered", list.get().len())}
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
        <Show when=move || !list.get().is_empty() fallback=move || view! {
            <div class="empty">
                <p class="empty-title">"No Machines Yet"</p>
                <p>"Register Machines From The Fleet Page"</p>
                <a href="/" class="btn btn-primary">"Go To Fleet"</a>
            </div>
        }>
            <div class="card-grid">
                {move || {
                    let wake_now = wake_sig.get();
                    let confirm_now = confirm.get();
                    let checked_now = checked.get();
                    list.get().into_iter().map(|ms| {
                        let id = ms.machine.id;
                        let on_wake = Callback::new({
                            let w = wake.clone();
                            move |_| w.run(id)
                        });
                        let on_del = Callback::new({
                            let d = del(id);
                            move |_| d(())
                        });
                        view! {
                            <MiniCard
                                ms=ms
                                waking=wake_now == Some(id)
                                confirming=confirm_now == Some(id)
                                checked=checked_now
                                on_wake=on_wake
                                on_del=on_del
                            />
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

// Compact Machine Card - Basic Info Plus Wake And Delete
#[component]
fn MiniCard(
    ms: MachineStatus,
    waking: bool,
    confirming: bool,
    checked: i64,
    on_wake: Callback<()>,
    on_del: Callback<()>,
) -> impl IntoView {
    let (pill_cls, pill_txt) = pill_state(&ms, checked);
    let name = ms.machine.name;
    let ip = ms.machine.ip_address;
    let mac = ms.machine.mac_address;
    let up = ms.up;
    let pill_class = format!("pill {pill_cls}");
    let wake_label = if waking { "Waking…" } else if up { "Online" } else { "Wake" };
    let del_cls = if confirming { "btn btn-sm btn-danger" } else { "btn btn-sm" };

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
            </div>
            <div class="card-actions">
                <button class="btn btn-sm" disabled=waking || up on:click=move |_| on_wake.run(())>
                    {wake_label}
                </button>
                <button class=del_cls on:click=move |_| on_del.run(())>
                    {if confirming { "Confirm?" } else { "Delete" }}
                </button>
            </div>
        </div>
    }
}
