use leptos::prelude::*;
use leptos_meta::{MetaTags, Stylesheet, Title, provide_meta_context};
use leptos_router::{
    StaticSegment,
    components::{A, Route, Router, Routes},
};

use crate::pages::{CorePage, SettingsPage};

// Web Ui Wrapper
pub fn shell(options: LeptosOptions) -> impl IntoView {
    view! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <AutoReload options=options.clone() />
                <HydrationScripts options/>
                <MetaTags/>
            </head>
            <body>
                <App/>
            </body>
        </html>
    }
}

// App Frame With Sidebar And Routes
#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();
    let (open, set_open) = signal(false);

    view! {
        <Stylesheet id="leptos" href="/pkg/daybreak.css"/>
        <Title text="Daybreak"/>
        <Router>
            <div class="shell">
                <button
                    class="mobile-toggle"
                    aria-label="Toggle Navigation"
                    on:click=move |_| set_open.set(!open.get())
                >
                    "≡"
                </button>
                <Sidebar open=open set_open=set_open/>
                <div class="shell-main">
                    <Routes fallback=|| "Page Not Found.".into_view()>
                        <Route path=StaticSegment("") view=CorePage/>
                        <Route path=StaticSegment("settings") view=SettingsPage/>
                    </Routes>
                </div>
            </div>
        </Router>
    }
}

// Vertical Navigation Bar
#[component]
fn Sidebar(open: ReadSignal<bool>, set_open: WriteSignal<bool>) -> impl IntoView {
    view! {
        <aside class=move || format!("sidebar{}", if open.get() { " open" } else { "" })>
            <button
                class="sidebar-toggle"
                aria-label="Collapse Navigation"
                on:click=move |_| set_open.set(!open.get())
            >
                {move || if open.get() { "«" } else { "»" }}
            </button>
            <div class="brand">
                <span class="brand-text">"DAYBREAK"</span>
            </div>
            <nav class="side-nav">
                <A href="/">
                    <svg
                        class="side-icon"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="1.5"
                    >
                        <rect x="3" y="4" width="18" height="12" rx="1.5"/>
                        <path d="M12 16v4M8 20h8"/>
                    </svg>
                    <span class="side-label">"Fleet"</span>
                </A>
                <A href="/settings">
                    <span class="side-icon">"⌘"</span>
                    <span class="side-label">"Settings"</span>
                </A>
            </nav>
        </aside>
    }
}
