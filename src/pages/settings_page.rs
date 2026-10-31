use leptos::prelude::*;
use leptos::task::spawn;

use crate::pages::ui::{later, pill_state, Toast};
use crate::server::{del_machine, wol_machine, MachineStatus};

// Machines Page - Compact Cards With Wake And Delete, Fed By Shared Fleet State
#[component]
pub fn SettingsPage(
    machines: ReadSignal<Vec<MachineStatus>>,
    checked_at: ReadSignal<i64>,
    refresh: Callback<()>,
) -> impl IntoView {
    let (wake_id, set_wake_id) = signal(None::<i64>);
    let (confirm_id, set_confirm_id) = signal(None::<i64>);
    let (toast, set_toast) = signal(None::<(String, bool)>);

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

    let del = move |id: i64| {
        let r = refresh.clone();
        move |_| {
            if confirm_id.get() == Some(id) {
                set_confirm_id.set(None);
                let (t, r2) = (set_toast, r);
                spawn(async move {
                    let ok = matches!(del_machine(id as i32).await, Ok(()));
                    t.set(Some(if ok {
                        (String::from("Machine Removed"), false)
                    } else {
                        (String::from("Delete Failed"), true)
                    }));
                    if ok {
                        r2.run(());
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
        </div>
        <Show when=move || !list.get().is_empty() fallback=move || view! {
            <div class="empty">
                <p class="empty-title">"No Machines Yet"</p>
                <p>"Register Machines From The Fleet Page"</p>
                <a href="/settings" class="btn btn-primary">"Go To Fleet"</a>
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
